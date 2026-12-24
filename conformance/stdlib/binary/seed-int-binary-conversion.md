# `Int` and `BinNat` conversions

Format: [conformance case format](../../README.md).
Spec: [§90](../../../spec/50-stdlib/90-binary-naturals.md) §1.
Frame: CAT-DATA-NUMERIC-INT-TO-BINNAT AC-2 and AC-3.

These are authored behavioral expectations, not executed cases. They are
based on the §90 contract and exact integer arithmetic. No external
references were consulted.

## stdlib/binary/int-to-bin-fitting-int-round-trip

- promise class: normative compatibility vector.
- spec: §90.1.
- given: For each listed nonnegative `Int` value, evaluate
  `bin_to_int (int_to_bin 64 value)`:

| `value` | expected `Int` result |
| ---: | ---: |
| 0 | 0 |
| 1 | 1 |
| 549755813887 (`2^39 - 1`) | 549755813887 |
| 9007199254740992 (`2^53`) | 9007199254740992 |
| 9223372036854775808 (`2^63`) | 9223372036854775808 |
| 18446744073709551615 (`2^64 - 1`) | 18446744073709551615 |

- expect: each result equals its input as an `Int`.
- measured: six finite round trips with 64 bits, including values above
  the exact-integer range of binary64 and above the signed 64-bit range.
- claimed: the `Int` to `BinNat` to `Int` round trip preserves each
  listed nonnegative input that fits the chosen width.
- gap: these vectors do not prove the round trip for every fitting input;
  §90 explicitly records this round trip as tested, not proved in Ken.
- why: the values cover zero, one, the frame's precision and signed-width
  boundaries, and the top value representable in 64 bits.

## stdlib/binary/int-to-bin-keeps-low-bits-in-low-first-order

- promise class: normative compatibility vector.
- spec: §90.1.
- given: Evaluate `int_to_bin 3 11` and
  `int_to_bin 39 549755813888` (`2^39`).
- expect: the first result is exactly
  `BinOf (PosBit True PosOne)`, whose value is 3; the second is
  `BinZero`. For the first input, the low three bits are `011`; the
  bit-reversed result would be 6 and is not accepted.
- measured: the exact constructor for one non-palindromic low-bit pattern
  and the result at the width boundary `2^39` with 39 bits.
- claimed: `int_to_bin` retains the low `bits` bits in the specified
  low-first representation and discards higher bits.
- gap: these inputs do not prove the rule for every width and value.
- why: the low-three-bit case distinguishes a bit-order reversal; the
  boundary case confirms that the first discarded bit contributes zero.

## stdlib/binary/int-to-bin-negative-is-zero

- promise class: normative compatibility vector.
- spec: §90.1.
- given: Evaluate `int_to_bin 64 (-1 : Int)`.
- expect: the result is `BinZero`.
- measured: one negative input at a positive bit width.
- claimed: a negative input maps to zero rather than being encoded by
  its magnitude or two's-complement low bits.
- gap: this vector does not cover every negative input or bit width.
- why: it directly distinguishes the specified negative-input behavior
  from signed or magnitude-preserving encodings.

## stdlib/binary/int-to-bin-zero-width-is-zero

- promise class: normative compatibility vector.
- spec: §90.1.
- given: Evaluate
  `int_to_bin 0 (18446744073709551615 : Int)`.
- expect: the result is `BinZero`.
- measured: a nonnegative, nonzero value at width zero.
- claimed: every zero-width conversion produces zero.
- gap: this is one input value; it does not prove the rule for every
  nonnegative `Int`.
- why: the positive control makes the width boundary observable instead
  of using zero as input, which would also produce `BinZero` at positive
  widths.

## stdlib/binary/bin-to-int-returns-the-binary-value

- promise class: normative compatibility vector.
- spec: §90.1.
- given: Evaluate `bin_to_int` on `BinZero`, `BinOf PosOne`, and
  `BinOf (PosBit True (PosBit False (PosBit True PosOne)))`.
- expect: the corresponding `Int` results are 0, 1, and 13.
- measured: three directly constructed `BinNat` values, independent of
  `int_to_bin`.
- claimed: `bin_to_int` returns the represented natural value as an
  `Int`.
- gap: these constructors do not cover every `BinNat` value.
- why: direct inputs keep this case from proving `bin_to_int` only by
  composing it with `int_to_bin`.

The round-trip case is a finite behavioral check. It does not claim a
completion proof for abstract `Int` inputs. Section 90 says `div_int` and
`mod_int` have no general laws for those inputs; `18a §5.2` separately
marks the `Integral Int` div-mod identity as postulate-only. No tests or
builds were run for this seed.
