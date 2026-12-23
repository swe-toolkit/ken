# 90. Binary natural numbers

`Data.Numeric.Binary` supplies a canonical binary carrier for pure natural
arithmetic. It lives in `catalog/packages/Data/Numeric/Binary.ken.md`.
Unlike structural `Nat`, a binary value needs a number of constructors
proportional to its bit width, not to its magnitude. The value laws relate
binary arithmetic to existing `Nat` arithmetic. They are not instructions to
convert large operands to `Nat` in order to do the arithmetic.

## 1. Carrier and operations

```ken
pub data BinPos : Type where {
  PosOne : BinPos;
  PosBit : (low : Bool) → (high : BinPos) → BinPos
}
export PosOne, PosBit

pub data BinNat : Type where {
  BinZero : BinNat;
  BinOf : (p : BinPos) → BinNat
}
export BinZero, BinOf

pub fn nat_of_bin (b : BinNat) : Nat
pub fn bin_of_nat (n : Nat) : BinNat
pub fn int_to_bin (bits : Nat) (value : Int) : BinNat
pub fn bin_to_int (n : BinNat) : Int
pub fn bin_width (b : BinNat) : Nat
pub fn bin_add (a : BinNat) (b : BinNat) : BinNat
pub fn bin_mul (a : BinNat) (b : BinNat) : BinNat
pub fn bin_sub (a : BinNat) (b : BinNat) : BinNat
pub fn bin_leq (a : BinNat) (b : BinNat) : Bool
pub fn bin_divmod (n : BinNat) (d : BinPos) : (q : BinNat) × BinNat
pub fn bin_of_digits (bytes : List UInt8) : BinNat
```

`BinZero` represents zero; `BinOf p` represents the positive value of `p`.
`PosOne` represents one. `PosBit low high` represents twice the positive
value of `high` plus one if `low` is `True`, otherwise plus zero. The low
bit comes first and the final one is mandatory. There is no leading-zero
form of a positive value.

`int_to_bin bits value` keeps the low `bits` bits of a nonnegative `value`,
so its result represents the remainder modulo `2^bits`. It returns `BinZero`
for negative inputs or a zero bit count. `bin_to_int n` returns the value of
`n` as an `Int`. The round trip from `Int` back to `Int` is tested on
nonnegative inputs that fit in the chosen width, not proved in Ken. Neither
conversion has a completion law: Ken provides no general laws for `div_int`
and `mod_int` on abstract `Int` operands.

`bin_divmod n d` returns the floor quotient and the remainder in that order.
The divisor is positive by construction; this operation never takes a zero
divisor. `bin_of_digits` folds ASCII digits most-significant first, starting
at zero and multiplying by ten before adding each digit. The empty list
produces zero. This is a numeric fold, not a validator. The fold's total
extension gives any non-digit octet the contribution zero, without omitting
its place. Restrict input to ASCII digits when reading a decimal numeral.

## 2. Completion laws

Let `N b = nat_of_bin b`. For the positive divisor `d`, its natural value
is `D = N (BinOf d)`. Each of these laws has a checked proof in the package.

| Proof | Contract |
| --- | --- |
| `bin_of_nat::value` | `N (bin_of_nat n) = n` |
| `nat_of_bin::value` | `bin_of_nat (N b) = b` |
| `bin_width::bounds` | Let `w = bin_width b`. If `w = 0`, `N b = 0`; otherwise `2^(w−1) ≤ N b < 2^w`. |
| `bin_add::value` | `N (bin_add a b) = add (N a) (N b)` |
| `bin_mul::value` | `N (bin_mul a b) = mul (N a) (N b)` |
| `bin_sub::value` | If `N b ≤ N a`, then `add (N (bin_sub a b)) (N b) = N a`; [§97](97-printf-format.md) uses this difference for unsigned wrap. |
| `bin_leq::value` | `bin_leq a b = leq_nat (N a) (N b)` |
| `bin_divmod::value` | For `(q, r) = bin_divmod n d`, `N n = add (mul (N q) D) (N r)` and `N r < D`. |
| `bin_of_digits::value` | `N (bin_of_digits bytes)` is the `Nat` decimal fold of `bytes`, with step `acc ↦ 10·acc + digit_value byte`. |

An operation whose result stays in `BinNat` does not call a Peano conversion
on its operands. The digit fold converts only a single digit at a time.
`nat_of_bin` itself builds the `Nat` value: a consumer should call it only
when that representation is required and its size is acceptable. In
particular, the HumanSize computation converts only its selected small
coefficients in the supported domain. See [§89](89-human-size.md).

The module adds no primitive, class, kernel rule or trusted assumption. It
does not provide signed arithmetic or an effectful parser. Existing private
carriers in other packages are outside this contract.
