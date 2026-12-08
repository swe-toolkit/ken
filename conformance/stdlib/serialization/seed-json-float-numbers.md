# JSON float numbers — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/71-serialization.md` §1;
`spec/10-kernel/18a-primitive-registry.md` §5.7.1;
`spec/30-surface/35-numbers.md` §§2.4, 5.
Package: `Data.Serialization.Json`, `Data.Serialization.JsonCodec`,
and the binary64 text conversions.
Frame: `SPEC-JSON-FLOAT-NUMBERS` AC-2.
Spec child: `30026767638fffa900a633f3f141bbdf0549f003`.

These are authored structured expectations, not executed cases. The
corpus has no executable runner. `F64(0x...)` denotes the exact IEEE-754
binary64 bit pattern; it is seed notation, not a Ken literal. `ASCII(s)`
denotes the exact ASCII string. Parsing expectations for halfway cases
follow from exact decimal values and round-to-nearest, ties-to-even;
formatting expectations are independent known answers, not obtained by
calling `String.toFloat` on the formatter's output. All rows requiring
these GAP primitives remain `(oracle; RED-UNTIL-SPEC-JSON-FLOAT-NUMBERS)`.
No Ken execution, package test, trust measurement, CI, publication, or
landing is claimed.

## Tagged token payloads stay distinct and opaque

### stdlib/serialization/json-float-token-payload-is-copied

- spec: §1.1–1.3.
- promise class: durable invariant.
- status: RED-UNTIL-SPEC-JSON-FLOAT-NUMBERS token extension lands.
- given: `JsonNumber (JsonInt 9007199254740993)`;
  `JsonNumber (JsonFloat F64(0x4340000000000000))`, whose float is
  exactly `9007199254740992`; and
  `JsonNumber (JsonFloat F64(0x4004000000000000))`, whose float is
  exactly `2.5`.
- expect: each value encodes to exactly one `TokNumber` with the same
  tag and unchanged payload; decoding that token reconstructs the same
  `JsonNumber`. The integer remains `9007199254740993`, not the
  neighboring binary64 value.
- false twins: converting `JsonInt` through `Float`, truncating a
  `JsonFloat`, or treating the two tags as one numeric representation
  is rejected.
- measured: both `JsonNumeric` constructors, an integer off the
  binary64 exact-integer range, and an exactly representable float.
- claimed: the token codec copies the tagged payload and performs no
  parsing, normalization, numeric conversion, or float comparison.
- gap: these instances do not independently prove the four generic
  codec laws.
- why: the exact integer differs from the float value by one, while
  the token's constructor and payload are observable independently.

### stdlib/serialization/json-float-token-preserves-unrestricted-payload

- spec: §1.1–1.3.
- promise class: durable invariant.
- status: RED-UNTIL-SPEC-JSON-FLOAT-NUMBERS token extension lands.
- given: `JsonNumber (JsonFloat F64(0x8000000000000000))` (negative
  zero), `JsonNumber (JsonFloat F64(0x7ff8000000000001))` (a NaN
  payload), and `JsonNumber (JsonFloat F64(0x7ff0000000000000))`
  (positive infinity).
- expect: `json_encode` preserves each entire `JsonFloat` payload in
  its singleton `TokNumber`; `json_decode` returns that same tagged
  payload, including the negative-zero sign and NaN payload bits.
- false twin: refusing or normalizing a token payload because it is
  negative zero, NaN, or infinity is rejected.
- measured: one signed zero and two non-finite binary64 payloads.
- claimed: token encoding preserves supplied `Float` payloads; it does
  not impose JSON text's finite-number boundary.
- gap: this does not assert that any such payload can be rendered as
  JSON text.
- why: the token codec's carrier boundary is distinct from the text
  conversions, which refuse non-finite values.

## Whole-string parsing and typed conversion boundary

### stdlib/serialization/json-float-parse-grammar-and-whole-input

- spec: 18a §5.7.1 Parsing.
- promise class: durable invariant.
- status: RED-UNTIL-String.toFloat (currently GAP).
- given: valid inputs `"0"`, `"-0"`, `"2.5"`, `"1e2"`,
  `"1E+2"`, and `"-0.5e-3"`; invalid inputs `""`, `" 1"`,
  `"1 "`, `"+1"`, `"01"`, `"1."`, `".1"`, `"0x1p0"`,
  `"NaN"`, `"Infinity"`, `"1e"`, and `"1e+"`.
- expect: every valid spelling returns `Some`; every invalid spelling
  returns `None` because the grammar consumes the whole string. In
  particular, `"-0"` returns negative zero. Other numeric values are
  fixed by the independent known-answer cases below.
- false twin: accepting whitespace, leading plus/zero, an incomplete
  fraction or exponent, hexadecimal syntax, or a non-finite name is
  rejected.
- measured: optional minus, integer/fraction/exponent productions,
  exponent sign, whole-input consumption, and excluded spellings.
- claimed: exactly the stated RFC 8259 number grammar is accepted.
- gap: this matrix does not enumerate all ASCII strings.
- why: each excluded form violates a distinct grammar boundary or
  whole-string condition.

### stdlib/serialization/json-float-parse-0.1-independent-known-answer

- spec: 18a §5.7.1 Parsing and Rendering; issue AC-2.
- promise class: normative compatibility vector.
- status: RED-UNTIL-String.toFloat (currently GAP).
- given: the exact input `"0.1"`.
- expect: `String.toFloat` returns
  `Some F64(0x3fb999999999999a)`. The independent rendering case
  expects that bit pattern to render as `ASCII("0.1")`.
- false twin: returning either adjacent binary64 value is rejected,
  even if its own formatter/parser pair round-trips.
- measured: one exact decimal-to-binary64 known answer, paired with
  an independently stated binary64-to-decimal answer.
- claimed: conversion of `"0.1"` is correctly rounded, not merely
  self-consistent with the formatter.
- gap: this does not establish correct rounding for all finite decimals.
- why: the expected bit pattern is fixed independently of either
  production conversion, so the pair cannot pass only by round-trip.

### stdlib/serialization/json-float-parse-rounds-once-ties-to-even

- spec: 18a §5.7.1 Parsing.
- promise class: normative compatibility vector.
- status: RED-UNTIL-String.toFloat (currently GAP).
- given: the exact halfway decimal
  `"1.00000000000000011102230246251565404236316680908203125"`,
  `"1.00000000000000011102230246251565404236316680908203124"`, and
  `"1.00000000000000011102230246251565404236316680908203126"`.
- expect: the halfway and lower inputs return `Some
  F64(0x3ff0000000000000)`; the higher input returns
  `Some F64(0x3ff0000000000001)`.
- false twin: double rounding, ties away from even, or choosing the
  lower value above the midpoint is rejected.
- measured: exact midpoint between `1.0` and its next binary64 value,
  plus decimal values on each side.
- claimed: parsing rounds the exact decimal once, to nearest, with ties
  to even.
- gap: these three observations do not establish correct rounding for
  every decimal magnitude.
- why: the midpoint's lower significand is even; moving the final
  decimal digit across it changes the required result.

### stdlib/serialization/json-float-parse-overflow-and-underflow

- spec: 18a §5.7.1 Parsing.
- promise class: durable invariant.
- status: RED-UNTIL-String.toFloat (currently GAP).
- given: `"1.7976931348623157e308"`,
  `"1.7976931348623159e308"`, `"1e400"`, `"3e-324"`,
  `"1e-324"`, `"-1e-400"`, and `"0e999999"`.
- expect: the first returns the maximum finite positive binary64
  `Some F64(0x7fefffffffffffff)`; the next two return `None` rather
  than infinity or a clamped value. `"3e-324"` returns the least
  positive subnormal `Some F64(0x0000000000000001)`;
  `"1e-324"` returns positive zero; `"-1e-400"` returns negative
  zero; and a zero significand remains zero regardless of exponent.
- false twins: overflow-to-infinity as a successful result, clamping,
  flushing every subnormal to zero, or losing the negative-zero sign is
  rejected.
- measured: finite overflow endpoint, rounded-to-infinity refusal,
  subnormal, underflow-to-zero, signed underflow, and zero significand.
- claimed: finite results including subnormals and signed zero are
  `Some`; a result that rounds to either infinity is `None`.
- gap: this does not exhaust every exponent or the exact overflow
  midpoint.
- why: independent binary64 endpoint and subnormal observations
  distinguish refusal, finite subnormal, and signed zero.

### stdlib/serialization/json-float-parse-exponents-exceeding-64-bits

- spec: 18a §5.7.1 Parsing.
- promise class: durable invariant.
- status: RED-UNTIL-String.toFloat (currently GAP).
- given: `"1e99999999999999999999"`,
  `"1e-99999999999999999999"`,
  `"-1e-99999999999999999999"`, and
  `"-0e99999999999999999999"`.
- expect: the positive huge exponent returns `None` because the
  exact decimal rounds to infinity; the positive nonzero tiny value
  returns positive zero; the negative tiny value and negative-zero
  significand return negative zero.
- false twin: narrowing or wrapping the exponent into a fixed-width
  integer and accepting a finite value, producing the wrong zero sign,
  or rejecting these syntactically valid numbers is rejected.
- measured: valid exponents well beyond 64 bits on overflow, finite
  underflow, and zero-sign preservation.
- claimed: exponent arithmetic preserves magnitude and sign without a
  fixed-width parse limit; zero significands retain the leading sign.
- gap: these cases do not identify the exact overflow midpoint.
- why: a fixed-width exponent wrap changes the required refusal or
  underflow result; negative cases pin signed zero separately.

## Shortest output and layout boundaries

### stdlib/serialization/json-float-render-known-shortest-values

- spec: 18a §5.7.1 Rendering.
- promise class: normative compatibility vector.
- status: RED-UNTIL-Float.toString (currently GAP).
- given: `F64(0x3fb999999999999a)`,
  `F64(0x4004000000000000)`, `F64(0x3ff0000000000001)`, and
  `F64(0x0000000000000001)`.
- expect: `Float.toString` returns, respectively,
  `Some ASCII("0.1")`, `Some ASCII("2.5")`,
  `Some ASCII("1.0000000000000002")`, and `Some ASCII("5e-324")`.
- false twin: a longer decimal that round-trips but is not shortest,
  or a decimal that parses to an adjacent binary64 value, is rejected.
- measured: an inexact familiar fraction, an exact finite value, the
  next value above one, and the least subnormal.
- claimed: minimize significant digits before layout, and emit a
  decimal that rounds back to the same binary64 representation.
- gap: these vectors do not exhaust equal-length candidate tie breaks.
- why: exact expected strings come from known binary64 values, not a
  parser call on the rendered result.

### stdlib/serialization/json-float-render-fixed-scientific-boundaries

- spec: 18a §5.7.1 Rendering.
- promise class: normative compatibility vector.
- status: RED-UNTIL-Float.toString (currently GAP).
- given: independent binary64 inputs
  `F64(0x3eb0c6f7a0b5ed8d)`, `F64(0x3e7ad7f29abcaf48)`,
  `F64(0x4415af1d78b58c40)`, `F64(0x444b1ae4d6e2ef50)`, and
  `F64(0xbe7ad7f29abcaf48)`; these are the nearest binary64 values
  to `10^-6`, `10^-7`, `10^20`, `10^21`, and `-10^-7`.
- expect: the rendered strings are exactly `"0.000001"`, `"1e-7"`,
  `"100000000000000000000"`, `"1e21"`, and `"-1e-7"`.
- false twin: using scientific notation at `k = -6` or `k = 20`,
  fixed notation at `k = -7` or `k = 21`, a positive exponent sign,
  or a leading exponent zero is rejected.
- measured: both sides of the fixed/scientific thresholds `-6` and
  `20`, lowercase exponent marker, and negative sign placement.
- claimed: fixed notation applies exactly when `-6 ≤ k < 21`; all
  other finite nonzero magnitudes use the specified scientific layout.
- gap: this pair does not enumerate every significand length or
  exponent value.
- why: input bit patterns are fixed independently of
  `String.toFloat`; exact strings follow the contract's examples and
  layout rule, not a production-pair round trip.

### stdlib/serialization/json-float-render-shortest-candidate-tie

- spec: 18a §5.7.1 Rendering.
- promise class: normative compatibility vector.
- status: RED-UNTIL-Float.toString (currently GAP).
- given: `F64(0x3ff0000800000000)`, whose exact value is
  `1.00000762939453125`. Two 17-digit candidates are
  `10000076293945312 × 10^-16` and
  `10000076293945313 × 10^-16`.
- expect: `Float.toString` returns
  `Some ASCII("1.0000076293945312")`, selecting the even coefficient.
  Both candidates are equally distant from the input and round back
  to this binary64 value; no 16-digit candidate lies in its rounding
  interval.
- false twin: selecting `"1.0000076293945313"` is rejected; it has
  the same digit count and round-trip result but its coefficient is odd.
- measured: minimum significant-digit count, equal-distance candidate
  tie, and the even-coefficient preference.
- claimed: after minimizing coefficient digits and choosing the closest
  candidate, an exact distance tie prefers even `c`.
- gap: this does not exercise a tie between candidates of equal parity.
- why: `1 + 2^-17` is the exact midpoint between the two decimal
  candidates; each is within half an ULP, and the first coefficient is
  even. The 16-digit neighbors are outside the rounding interval.

### stdlib/serialization/json-float-render-zero-and-nonfinite

- spec: 18a §5.7.1 Rendering.
- promise class: durable invariant.
- status: RED-UNTIL-Float.toString (currently GAP).
- given: `F64(0x0000000000000000)`,
  `F64(0x8000000000000000)`, a NaN, positive infinity, and negative
  infinity.
- expect: positive zero renders as `Some ASCII("0")`; negative zero
  renders as `Some ASCII("-0")`; each non-finite value returns
  `None`.
- false twin: collapsing signed zeros or rendering a non-finite value
  as a JSON number is rejected.
- measured: both zero signs and all three non-finite classes.
- claimed: zero has a specified sign-preserving spelling; no NaN or
  infinity has a text representation.
- gap: this does not enumerate NaN payloads because all NaNs share the
  same refusal result.
- why: expected results distinguish the two zero bit patterns and
  exclude each non-finite class.

## Coverage boundary

This seed covers the binary64 extension's token-payload preservation,
whole-string number grammar, independent known answers, nearest-even
rounding, overflow refusal, exponents beyond 64 bits, subnormal and
signed-zero behavior, shortest-candidate tie selection, and fixed /
scientific layout boundaries. The token extension is not yet in the
catalog, and both text-conversion primitives are GAP. Accordingly, the
required reachability pass cannot yet exercise these inputs through a
landed producer; the rows remain explicitly red until those producers
land. No per-fixture producer reachability result is claimed.
`JsonText` remains integral-only and does not parse or render these float
payloads. The token codec makes no
finiteness claim; the separate text conversions do. The seed does not
execute the corpus runner, prove the generic token laws, measure
`trusted_base()`, or establish the primitive implementations' agreement
with an independent runtime oracle. It does not exhaust every rounding
interval or formatter candidate tie.

Clean-room record: first-party Ken specification; bit patterns and tie
cases are grounded with exact rational arithmetic and the IEEE-754
rounding rule, not a parser/renderer round trip. No reference source was
consulted. No reference contact.
