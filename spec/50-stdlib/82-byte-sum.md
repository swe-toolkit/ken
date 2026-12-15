# 82. Byte checksums for `sum`

`Data.Binary.Sum` computes the BSD and System V checksums of a `List UInt8`.
Each can be computed in one pass over chunks with a single `Int`
accumulator. Neither checksum authenticates the input. The package lives at
[`catalog/packages/Data/Binary/Sum.ken.md`][sum-package].
It is separate from `Data.Binary.Checksum`, the base-257 fold used by
[tree mirror verification](74-mirror-verification.md).

## 1. Operations

The public types are:

```ken
pub fn bsd_sum_step (s : Int) (byte : UInt8) : Int
pub fn bsd_sum_from (s : Int) (bytes : List UInt8) : Int
pub fn bsd_sum (bytes : List UInt8) : Int

pub fn sysv_total_step (t : Int) (byte : UInt8) : Int
pub fn sysv_total_from (t : Int) (bytes : List UInt8) : Int
pub fn sysv_finish (t : Int) : Int
pub fn sysv_sum (bytes : List UInt8) : Int

pub fn sum_blocks (block_size : Int) (byte_count : Int) : Int
```

Both `_from` functions fold left: an empty list leaves the accumulator
unchanged; for a head byte and tail, advance the accumulator with the
corresponding step and continue on the tail. The byte contributes its
unsigned value `uint8_to_int byte`.

- **BSD.** `bsd_sum_step s byte` adds the byte to the 16-bit right rotation
  of `s`, then takes the remainder modulo 65536. The rotated value is
  `add_int (div_int s 2) (mul_int (mod_int s 2) 32768)`. The outgoing
  state is the checksum so far. `bsd_sum bytes` is `bsd_sum_from 0 bytes`.
  From zero, the state stays in `[0, 65536)`.
- **System V.** `sysv_total_step t byte` computes
  `mod_int (add_int t (uint8_to_int byte)) 4294967296`. Reduction modulo
  2^32 is part of **each step**, not just a rule for final output; the
  total reached from zero stays in `[0, 4294967296)`. `sysv_finish t`
  adds `mod_int t 65536` to `div_int t 65536`, then applies the same
  operation once more to that sum. `sysv_sum bytes` is
  `sysv_finish (sysv_total_from 0 bytes)`. Carry the **total** across
  chunks and finish once, after the last chunk.
- **Block count.** For positive `block_size` and nonnegative `byte_count`,
  `sum_blocks block_size byte_count` computes
  `div_int (add_int byte_count (sub_int block_size 1)) block_size`.
  Zero bytes gives zero blocks. Values outside the stated domain have
  no block-count contract.

The step equations use the existing `Int` primitives in the
[primitive registry](../10-kernel/18a-primitive-registry.md). The range
and rotation descriptions apply to the bounded states above; the chunk
laws do not require an accumulator range premise.

## 2. Client boundary

A chunked reader starts the chosen checksum state at zero and adds each
chunk's length to its separate `Int` byte count. The package neither
counts bytes as part of the checksum state nor reads input. BSD (`-r`,
the default) uses block size 1024 and prints the checksum as five decimal
digits with leading zeros. System V (`-s`) uses block size 512 and prints
the checksum in decimal without padding. The client handles option
parsing, formatting, and printing a filename after the block count when
one was given.

## 3. Completion laws

These are the only checked laws. Their statements use `list_append`
from `Data.Collections.Derived`.

```ken
pub theorem bsd_sum_chunked (s : Int) (xs : List UInt8) (ys : List UInt8)
    : Equal Int
        (bsd_sum_from s (list_append UInt8 xs ys))
        (bsd_sum_from (bsd_sum_from s xs) ys)

pub theorem sysv_sum_chunked (t : Int) (xs : List UInt8) (ys : List UInt8)
    : Equal Int
        (sysv_total_from t (list_append UInt8 xs ys))
        (sysv_total_from (sysv_total_from t xs) ys)
```

Together these discharge law 1: a reader can feed two chunks in order
without changing the checksum. BSD uses the returned state directly;
System V rewrites the total under `sysv_finish`. Both proofs recurse on
`xs`: the empty case is reflexivity, and the cons case uses the law for
the tail with the advanced accumulator. No arithmetic law is needed.

### Contracted properties, not checked laws

The following contracts are unproved here, not theorem exports or
postulates. Their observations in §4 do not stand in for proofs.

2. **Range (`bsd_sum_range`, `sysv_sum_range`).** For every `xs : List
   UInt8`, both `bsd_sum xs` and `sysv_sum xs` are in `[0, 65536)`. This
   is the range the client formats. The missing arithmetic fact is the
   range of `mod_int` on a nonnegative dividend and positive divisor;
   the System V bound also uses the two carry folds. See BSD 65505 on
   256 `z` bytes and System V 50290 on 1025 `q` bytes.
3. **System V permutation (`sysv_sum_permutation`).** For `xs, ys : List
   UInt8`, `Data.Collections.Derived.Perm UInt8 uint8_deceq_eq xs ys`
   entails `Equal Int (sysv_sum xs) (sysv_sum ys)`. This uses the existing
   count-based permutation relation and the catalog's `UInt8` Boolean
   equality. The missing arithmetic fact is the interchange of `add_int`
   and `mod_int` that makes successive total steps commute. A general
   lemma lifting commuting fold steps to invariance under `Perm` also
   belongs in `Data.Collections.Derived`, not in Sum. See `abc` LF and
   `cba` LF: both give 304 in System V, but their BSD checksums differ.
4. **Least block count (`sum_blocks`).** For `B, n : Int` with `B > 0`
   and `n >= 0`, `sum_blocks B n` is the least nonnegative integer `k`
   with `k * B >= n`. This gives the client its displayed block count.
   The missing fact is the ceiling-division
   characterization of `div_int`. See 513 bytes giving 1 block in BSD
   and 2 in System V.

## 4. Worked observations and refused twins

The table shows the checksum and block count fields from GNU coreutils
9.7 `sum` on stdin in the C locale. LF is byte `0x0A`. Columns show the
client's decimal formatting; the package returns integers.

| Input | BSD (`-r`) | System V (`-s`) |
|---|---|---|
| Empty | `00000 0` | `0 0` |
| `abc` LF | `08288 1` | `304 1` |
| `cba` LF | `24671 1` | `304 1` |
| 256 `z` bytes | `65505 1` | `31232 1` |
| 513 `q` bytes | `00081 1` | `57969 2` |
| 1025 `q` bytes | `00049 2` | `50290 3` |

For the last row, feeding 1000 bytes then 25 from the carried state
must give the same checksums as feeding all 1025 at once. System V
finishes only after the last 25 bytes.

| Refused change | Observation | Required | Refused |
|---|---|---|---|
| BSD adds before rotating | `abc` LF | `08288` | `04144` |
| System V discards high bits instead of folding carries | 1025 `q` bytes | `50290` | `50289` |
| System V omits the per-step reduction | Start at `4294967295`, feed the single byte `1`, then finish | `0` | `1` |

The last twin is a small witness of the reduction seen on long input:
16,843,010 bytes of `0xFF` give `254 32897` under GNU 9.7 `sum -s`.
An unreduced total would finish to 255. The seed exercises the small
witness, not the 16,843,010-byte input:

```ken
sysv_finish (sysv_total_from (4294967295 : Int) (Cons UInt8 (1 : UInt8) (Nil UInt8)))
```

[sum-package]: ../../catalog/packages/Data/Binary/Sum.ken.md
