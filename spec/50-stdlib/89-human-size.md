# 89. Human-readable size scaling

`Data.Text.HumanSize`, in `catalog/packages/Data/Text/HumanSize.ken.md`,
scales a nonnegative count and renders the result as C-locale ASCII bytes.
It takes a `BinNat` from [§90](90-binary-naturals.md). A supported input
`b` has `bin_width b ≤ 64`, equivalently `0 ≤ nat_of_bin b < 2^64`.
The operation rounds upward using exact arithmetic, not floating point.

This is the scaling operation for a future `numfmt --to` client and for
human-readable `ls` and `du` sizes. It does not parse a count or suffix,
implement `--from`, select fields, pad output, add a newline, or perform I/O.

## 1. Representation and arithmetic

```ken
pub data HumanScale = HumanSi | HumanIec | HumanIecI
export HumanSi, HumanIec, HumanIecI

pub data HumanSize = HumanExact Nat | HumanTenths Nat Nat | HumanWhole Nat Nat
export HumanExact, HumanTenths, HumanWhole

pub fn human_base (s : HumanScale) : Nat
pub fn human_unit_power (s : HumanScale) (k : Nat) : Nat
pub fn human_size_of (s : HumanScale) (b : BinNat) : HumanSize
pub fn human_tenths (s : HumanScale) (h : HumanSize) : Nat
pub fn human_step (s : HumanScale) (h : HumanSize) : Nat
pub fn human_render (s : HumanScale) (h : HumanSize) : Bytes
pub fn human_size (s : HumanScale) (b : BinNat) : Bytes =
  human_render s (human_size_of s b)
```

Write `n = nat_of_bin b` for the input's mathematical value. For scale `s`,
let `B = human_base s`: 1000 for `HumanSi`, and 1024
for both IEC scales. Let `P(k) = human_unit_power s k = B^k`, with
`P(0) = 1`. The last `Nat` in a scaled result is the unit number `k`.
`HumanExact n` is unscaled. `HumanTenths t k` represents `t/10` units
as one decimal place, and `HumanWhole w k` represents `w` units as an
integer. The two IEC modes differ only in the rendered suffix.

For a positive divisor `d`, `ceil(x/d)` is the least natural number `q`
with `x ≤ q·d`. It is not rounding to the nearest integer. Choose the
representation as follows:

1. If `n < B`, return `HumanExact n`.
2. Otherwise start at `k = 1`. While `k < 6` and `(B−1)·P(k) < n`,
   advance to `k+1`. This is the carry into the next unit: the whole
   coefficient rounded up at `k` would reach `B` or greater. Apply the
   precision selection at the **final** unit, not at the old unit.
3. Set `t = ceil(10·n/P(k))`. If `t ≤ 99`, return `HumanTenths t k`.
   Otherwise return `HumanWhole (ceil(n/P(k))) k`. The whole route
   rounds the original `n`, not a previously rounded coefficient.

The computation compares, multiplies, and divides in `BinNat`, including
when it builds `B` and `P(k)`. `nat_of_bin` in the equations describes the
meaning of the input; the executable scaler does not first convert that
input to `Nat`. It converts only the chosen coefficient: an in-domain
exact or whole coefficient is at most 1023, a tenths coefficient is at
most 99, and the unit number is at most six. Construct examples and test
inputs with `bin_of_digits`, not a unary numeral of the whole input.

For example, with `HumanSi`, `1100` gives `1.1k`, `1101` gives `1.2k`,
and `9950` gives `10k`. With `HumanIec`, `1047552` gives `1023K` but
`1047553` gives `1.0M`. Exact powers enter their new unit as `1.0`.

Unit six is E. It is reached **inside** the domain (for example, `n = B^6`),
but its coefficient does not saturate there. Outside the domain scaling
remains total: unit selection stops at six even if a `HumanWhole`
coefficient reaches `B` or greater. This does not add Z, Y, R, or Q.
There is no promised compatibility or exact decimal rendering outside
this domain.

The laws compare results in integer tenths of the original count's unit.
These measures, like `human_unit_power`, are `Nat` values whose size
grows with the value, as [§90](90-binary-naturals.md) says of
`nat_of_bin`. They state the laws; a client should not evaluate them at
large units. To order two results at run time, compare their inputs with
`bin_leq`: L4 carries that order to the display.

| Representation | `human_tenths s h` | `human_step s h` |
| --- | --- | --- |
| `HumanExact n` | `10·n` | `10` |
| `HumanTenths t k` | `t·P(k)` | `P(k)` |
| `HumanWhole w k` | `10·w·P(k)` | `10·P(k)` |

`human_step` is the spacing between adjacent coefficients at the returned
precision and unit; it is not the next output across a unit boundary.

## 2. Rendering

Let `human_digits n` be the ASCII bytes of `render_decimal` applied to
the nonnegative integer represented by `n`. Use the existing renderer
from `Capability.Parsing.Numeric`, not a second decimal renderer. All
coefficients that require decimal rendering in the input domain are
below 1024, within the renderer's documented `10^16` bound. Its checked
digit law is not a read-back or injectivity law.

For `k` from one through six, `human_suffix s k` selects these bytes:

| Scale | 1 | 2 | 3 | 4 | 5 | 6 |
| --- | --- | --- | --- | --- | --- | --- |
| `HumanSi` | `k` | `M` | `G` | `T` | `P` | `E` |
| `HumanIec` | `K` | `M` | `G` | `T` | `P` | `E` |
| `HumanIecI` | `Ki` | `Mi` | `Gi` | `Ti` | `Pi` | `Ei` |

There is no suffix for `HumanExact`. In the equations below `q10 t`
and `r10 t` are the natural quotient and remainder by ten; on selected
`HumanTenths` values each renders as one digit. `human_join` concatenates
bytes in written order. The private constant `human_point` is `b"."`.
Render with no spaces. Only suffix indices from one to six have
compatibility meaning.

## 3. Completion laws

The package must furnish checked bodies for the eight declarations below.
`ten_times x = 10·x` and `prior_power s k = (B−1)·P(k−1)` (for positive
`k`) are private arithmetic names in the statements. `in_units k` is
`IsTrue (bool_and (leq_nat one k) (leq_nat k six))`. `and` is propositional
conjunction.

`carry_facts s n h` is `Bottom` for `HumanExact`. For `HumanTenths t k`,
it requires `in_units k`, `10 ≤ t ≤ 99`, and `k = 1` or
`prior_power s k < n`. For `HumanWhole w k`, it requires `in_units k`,
`10 ≤ w`, `w < B` or `k = 6`, and the same lower-unit exclusion. The
numeric tests are `IsTrue` of the corresponding Boolean comparison.
`precision_facts s n h` is `Top` for `HumanExact`; for `HumanTenths t k`
it is `IsTrue (leq_nat (ten_times n) (mul ninety_nine (human_unit_power s k)))`;
for `HumanWhole w k` the comparison is the strict converse.
`domain_facts s h` is `Top` for `HumanExact`, `in_units k` for
`HumanTenths t k`, and `and (in_units k) (IsTrue (lt_nat w (human_base s)))`
for `HumanWhole w k`. `sixty_four` denotes 64.

```ken
pub theorem human_below_base (s : HumanScale) (b : BinNat)
      (small : IsTrue (lt_nat (nat_of_bin b) (human_base s)))
    : Equal HumanSize (human_size_of s b) (HumanExact (nat_of_bin b))

pub theorem human_round_up (s : HumanScale) (b : BinNat)
    : IsTrue (leq_nat (ten_times (nat_of_bin b)) (human_tenths s (human_size_of s b)))

pub theorem human_within_step (s : HumanScale) (b : BinNat)
    : IsTrue (lt_nat (human_tenths s (human_size_of s b))
        (add (ten_times (nat_of_bin b)) (human_step s (human_size_of s b))))

pub theorem human_monotone (s : HumanScale) (b : BinNat) (c : BinNat)
      (ordered : IsTrue (leq_nat (nat_of_bin b) (nat_of_bin c)))
    : IsTrue (leq_nat
        (human_tenths s (human_size_of s b))
        (human_tenths s (human_size_of s c)))

pub theorem human_carry_unit (s : HumanScale) (b : BinNat)
      (scaled : IsTrue (leq_nat (human_base s) (nat_of_bin b)))
    : carry_facts s (nat_of_bin b) (human_size_of s b)

pub theorem human_precision (s : HumanScale) (b : BinNat)
    : precision_facts s (nat_of_bin b) (human_size_of s b)

pub theorem human_domain_unit (s : HumanScale) (b : BinNat)
      (bounded : IsTrue (leq_nat (bin_width b) sixty_four))
    : domain_facts s (human_size_of s b)

pub theorem human_render_equations (s : HumanScale) (n : Nat) (t : Nat) (w : Nat) (k : Nat)
    : and (Equal Bytes (human_render s (HumanExact n)) (human_digits n))
        (and
          (Equal Bytes (human_render s (HumanTenths t k))
            (human_join (human_digits (q10 t))
              (human_join human_point (human_join (human_digits (r10 t)) (human_suffix s k)))))
          (Equal Bytes (human_render s (HumanWhole w k))
            (human_join (human_digits w) (human_suffix s k))))
```

L1 `human_below_base` gives identity before the first unit. L2
`human_round_up` and L3 `human_within_step` pin the exact ceiling of the
numeric display value. L4 `human_monotone` lets a client preserve order
when displaying counts. L5 `human_carry_unit` fixes the post-carry unit
and the coefficient's form; L6 `human_precision` fixes the one-decimal
threshold. Together L2, L3, L5 and L6 determine the scaled representation.
L7 `human_domain_unit` rules out saturated coefficients **including at E**
for in-domain clients. L8 `human_render_equations` relates each named
representation to its byte spelling. It is not a parse/render theorem.

The scaler's quotient, remainder, ceiling, and exponentiation helpers
are private. The proofs use the value laws from §90 to relate their binary
operations to `Nat` arithmetic. No new primitive, class, kernel rule or
trusted identity is part of this contract.

## 4. Compatibility boundary

The in-domain contract is exact ceiling. GNU coreutils 9.7 `numfmt`
`--to=iec` and `--to=iec-i` can produce a lower tenth at E near exact
rounding boundaries. The error is not reproduced. The two GNU callers
are not interchangeable oracles: `ls -lh` and `du -h --apparent-size`
agreed with exact ceiling on the measured file-size cases at issue.
Record the ruled `numfmt` divergences by value in the build-side test,
not as conformance seed requirements. In particular, neither a large
count's printed bytes nor finite comparisons establish the Completion
laws.
