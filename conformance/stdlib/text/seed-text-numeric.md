# Capability.Parsing.Numeric conformance seed

Format: `../../README.md`. These cases pin the black-box semantics of
`Capability.Parsing.Numeric`: CC2 decimal parsing and decimal rendering.
Parser locations are Unicode-scalar (`List Char`) indexes, not byte offsets.
`Int` is arbitrary-precision, so these cases do not rely on overflow failure.

## AC7 — decimal parsing and located failures

### text/numeric/valid-decimal-parse

- given: the text `"123"`.
- expect: `parse_nat "123" = Ok 123`.
- why: pins left-to-right base-ten accumulation and rejects a parser that
  merely validates the characters without accumulating their value.

### text/numeric/empty-input-located-at-zero

- given: the empty text `""`.
- expect: `parse_nat "" = Err (MkNumericError EmptyInput 0)`.
- why: distinguishes empty input from an invalid digit and requires the
  minimal located carrier even when no character was consumed.

### text/numeric/invalid-digit-exact-char-index

- given: the text `"12x4"`.
- expect: `parse_nat "12x4" = Err (MkNumericError InvalidDigit 2)`.
- why: the exact index defeats a location-free implementation and one-based
  variants. Parsing stops at the first invalid character.

### text/numeric/signed-decimal-parse

- given: the text `"-42"`.
- expect: `parse_int "-42" = Ok (-42)`.
- why: pins the optional leading minus and confirms that its character counts
  toward later error locations.

## CAT-DATA-NUMERIC-DECIMAL-PRINTER — exact rendering

`render_decimal` returns a `List Char`; quoted outputs below denote the
exact sequence of ASCII characters in that list.

### text/numeric/render-decimal-known-answers

**RED-UNTIL-CAT-DATA-NUMERIC-DECIMAL-PRINTER**

- spec: `59 §10`; `35 §2.1`.
- frame: `CAT-DATA-NUMERIC-DECIMAL-PRINTER`, AC-1.
- promise class: normative compatibility vector.
- given: pass each listed nonnegative `Int` to `render_decimal`.
- expect: the returned character sequences are:

| Int value | Expected characters |
| --- | --- |
| `0` | `"0"` |
| `9` | `"9"` |
| `10` | `"10"` |
| `120` | `"120"` |
| `9999999999999999` (`10^16 - 1`) | `"9999999999999999"` |
| `10000000000000000` (`10^16`) | `"10000000000000000"` |
| `99999999999999999` (`10^17 - 1`) | `"99999999999999999"` |
| `100000000000000000` (`10^17`) | `"100000000000000000"` |
| `18446744073709551616` (`2^64`) | `"18446744073709551616"` |

- measured: none; expected spellings are derived from the values, not
  implementation output.
- claimed: the listed nonnegative inputs have their exact unpadded decimal
  spelling, including values at and beyond the former bound.
- gap: finite vectors do not establish exact rendering for every
  nonnegative `Int`; the alphabet theorem does not prove numeric correctness.
- why: the vectors cover zero, short digit order including an internal
  zero, both sides of the former boundary, and a value above 64 bits.

### text/numeric/render-decimal-negative-is-zero

- spec: `59 §10`.
- promise class: normative compatibility vector.
- given: pass `-1` and `-18446744073709551616` (`-2^64`) to `render_decimal`.
- expect: both returned `List Char` values contain only the character `0`.
- measured: none; this is derived from the specified negative-input rule.
- claimed: negative values render as the single digit `0`, without a sign.
- gap: these two inputs do not prove the rule for every negative `Int`.
- why: the large negative input checks that the renderer does not expose a
  sign or a magnitude digit when the input is outside the old range.

### text/numeric/render-decimal-2000-digit-product

**RED-UNTIL-CAT-DATA-NUMERIC-DECIMAL-PRINTER**

- spec: `59 §10`; `35 §2.1`.
- frame: `CAT-DATA-NUMERIC-DECIMAL-PRINTER`, AC-1.
- promise class: normative compatibility vector.
- given: the nonnegative `Int` `n = (10^1000 - 1) * (10^1000 - 1)`.
- expect: exactly 2,000 characters: 999 copies of `9`, then `8`, then
  999 copies of `0`, then `1`.
- measured: none; `(10^1000 - 1)^2 = 10^2000 - 2 * 10^1000 + 1`
  gives this output independently of the renderer.
- claimed: the renderer preserves the exact digits of this 2,000-digit
  value rather than truncating at a fixed width.
- gap: this one large value does not prove behavior for every larger `Int`.
- why: the varied digit sequence crosses the former bound and exercises
  both high and low positions in the rendered list.

## Trust and scope

The implementation is ordinary catalog Ken. It adds no primitive, postulate,
kernel rule, prelude entry, or Cargo dependency. The seed does not authorize a
universal `String` round-trip law or lawful String/Bytes key instances.
