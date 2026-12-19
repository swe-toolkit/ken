# Duration text

> **Status: DRAFT v0** (SPEC-DATA-TIME-DURATION-TEXT). This chapter states
> the contract and Completion laws. It does not deliver a catalog package,
> checked law bodies, or a conformance seed.

## 1. Exact seconds

`Data.Time.DurationText` (`catalog/packages/Data/Time/DurationText.ken.md`)
reads one duration operand for the future `examples/sleep` client. It is pure:
it consumes a list of raw bytes (§37.2.6) without decoding text or consulting
a clock. A client with a `Bytes` operand uses `bytes_to_list` first.

```ken
pub data DecimalSeconds : Type where {
  MkDecimalSeconds : (coefficient : Int) → (fraction_digits : Nat) → DecimalSeconds
}

export MkDecimalSeconds

pub fn parse_duration (operand : List UInt8) : Option DecimalSeconds
```

`MkDecimalSeconds c k` represents exactly `c / 10^k` seconds. `Int` is
arbitrary precision; the parser emits only nonnegative coefficients. The
constructor itself has no nonnegativity premise. The parser does not normalize
the result: it retains the number of fraction digits, including zeros. Inputs
with the same duration can therefore give different pairs. The law equalities
below compare the result structure, not equivalence of the rational values.
The fraction count is at most the input length; the parser never constructs a
Peano denominator or rounds to a fixed time unit.

## 2. Byte grammar and result

An operand is `number` followed by zero or one `suffix`, with no other bytes.
Here `digit` is ASCII `0`–`9` (`0x30`–`0x39`), and `.` is `0x2E`.

```text
number  = digit+ | digit* "." digit*
suffix  = "s" | "m" | "h" | "d"
```

The dot form must have at least one digit across its two sides. Either side
alone may be empty, so `.5` and `0.` are accepted, but `.` is not. The suffix
bytes are lowercase ASCII `s` (`0x73`), `m` (`0x6D`), `h` (`0x68`), and `d`
(`0x64`). The parser consumes the whole operand. Any other input returns
`None`, including empty input, signs, whitespace, repeated dots, repeated
suffixes, uppercase suffixes, and non-ASCII bytes.

For a valid number, read the digits in order, omitting the dot. If their
integer value is `n`, the result coefficient is `n` times the suffix's scale:

| Suffix | Scale in seconds |
| --- | ---: |
| Absent or `s` | 1 |
| `m` | 60 |
| `h` | 3600 |
| `d` | 86400 |

The fraction count is the number of digits after the dot, or `Zero` when
there is no dot. The scale multiplies the entire coefficient and does not
change this count. For example, `1.5m` yields `MkDecimalSeconds 900 1`
(90 seconds), `00.0010s` yields `MkDecimalSeconds 10 4` (1/1000 second),
and `0.000000001` yields `MkDecimalSeconds 1 9`.

The grammar deliberately rejects some inputs accepted by GNU coreutils 9.7,
including `+0`, ` 0` (leading space), `1e-9`, `0x0`, and `inf`. These are
client compatibility divergences, not additional input forms for the parser.
Summing operands, converting to clock nanoseconds, deadline range checks, calls
to `monotonic_now` or `sleep_until`, and diagnostic text are client work. For a
nonnegative duration, converting with round-up uses `c × 10^(9−k)` if `k ≤ 9`,
and ceiling division of `c` by `10^(k−9)` otherwise. The client can do this with
existing `Int` operations; the parser does not round, even for more than nine
fraction digits.

## 3. Completion laws

These four named laws require checked proofs without new trusted facts. Use
`Equal` on `Option DecimalSeconds` for exact structural results, and the
proposition-sorted `And` from `Core.Logic.Conjunction` to collect clauses.
`IsTrue` is from `Core.Classes.LawfulClasses`, `length` from
`Data.Collections.List`, `list_append` and `list_all` from
`Data.Collections.Derived`, and `is_some` from `Data.Sums.Combinators`.

The following helper names are private notation in the signatures:

- `digits_value : List UInt8 → Int` is the big-endian digit fold. It starts at
  zero and replaces `acc` by `add_int (mul_int acc 10) d`, with `d` the byte's
  code minus `0x30`. `digits_value` on an empty list is zero. Only digit lists
  are used in the value laws.
- `is_number_text : List UInt8 → Bool` is true exactly for `number` in §2.
  `is_duration_text : List UInt8 → Bool` is true exactly for the full grammar:
  `is_number_text` holds on the entire input, or the last byte is one of the
  four suffixes and `is_number_text` holds on the prefix before it. Neither
  classifier is defined in terms of `parse_duration`.
- `duration_is_digit : UInt8 → Omega` holds exactly for ASCII decimal digits.
  `duration_nonempty : List UInt8 → Omega` holds exactly for nonempty lists.
- `duration_append_byte xs b` appends the singleton byte `b` to `xs`.
  `duration_s`, `duration_m`, `duration_h`, `duration_d`, and `duration_dot`
  are the `UInt8` constants for the corresponding §2 bytes.
  `duration_minute_scale`, `duration_hour_scale`, and `duration_day_scale`
  are the `Int` constants 60, 3600, and 86400.

```ken
pub theorem duration_default_seconds (t : List UInt8)
  (number : IsTrue (is_number_text t))
  : Equal (Option DecimalSeconds)
      (parse_duration (duration_append_byte t duration_s))
      (parse_duration t)

pub theorem duration_suffix_scale
  (t : List UInt8) (c : Int) (k : Nat)
  (number : IsTrue (is_number_text t))
  (seconds : Equal (Option DecimalSeconds)
    (parse_duration t) (Some DecimalSeconds (MkDecimalSeconds c k)))
  : And
      (Equal (Option DecimalSeconds)
        (parse_duration (duration_append_byte t duration_m))
        (Some DecimalSeconds (MkDecimalSeconds (mul_int duration_minute_scale c) k)))
      (And
        (Equal (Option DecimalSeconds)
          (parse_duration (duration_append_byte t duration_h))
          (Some DecimalSeconds (MkDecimalSeconds (mul_int duration_hour_scale c) k)))
        (Equal (Option DecimalSeconds)
          (parse_duration (duration_append_byte t duration_d))
          (Some DecimalSeconds (MkDecimalSeconds (mul_int duration_day_scale c) k))))

pub theorem duration_decimal_value
  : And
      ((a : List UInt8) → (b : List UInt8) →
        list_all UInt8 duration_is_digit a → list_all UInt8 duration_is_digit b →
        duration_nonempty (list_append UInt8 a b) →
        Equal (Option DecimalSeconds)
          (parse_duration (list_append UInt8 (duration_append_byte a duration_dot) b))
          (Some DecimalSeconds
            (MkDecimalSeconds (digits_value (list_append UInt8 a b)) (length UInt8 b))))
      ((a : List UInt8) → list_all UInt8 duration_is_digit a → duration_nonempty a →
        Equal (Option DecimalSeconds)
          (parse_duration a) (Some DecimalSeconds (MkDecimalSeconds (digits_value a) Zero)))

pub theorem duration_refuses_outside_grammar (t : List UInt8)
  : Equal Bool (is_some DecimalSeconds (parse_duration t)) (is_duration_text t)
```

`duration_default_seconds` lets the client treat explicit and implicit seconds
identically. `duration_suffix_scale` gives the conversion for each larger unit
without changing the fraction count; three separate conjunct theorems are
also acceptable. `duration_decimal_value` gives the exact result for both
bare-number forms, including integers without a dot. The first three laws
determine the result for every grammatical operand. Only
`duration_refuses_outside_grammar` also rules out accepting an extra form such
as `+0`; its Boolean equality states acceptance and refusal in both directions.

No new primitive, class, kernel rule, or Integer algebra axiom is required by
these signatures. The spec does not claim that the catalog proofs already exist.
