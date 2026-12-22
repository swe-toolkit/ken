# `Data.Binary.Sum` conformance seed

Format: [conformance case format](../../README.md).
Spec: [§82](../../../spec/50-stdlib/82-byte-sum.md).
Frame: SPEC-DATA-BINARY-SUM AC-2.
AC-1 base: `d7573eb60adc017df3924a97acc00c1816bb6845`.

These are authored expectations, not executed cases. The structured
Markdown corpus has no executable runner. The GNU coreutils 9.7 rows
below are the measurements recorded in §82; I did not contact GNU or
consult external source. Package results are integers; the displayed
zero-padding is a client concern, so the cases assert integer checksums
and block counts separately.

## Input fixtures

Use `bytes_to_list` on byte strings, where `\n` is LF (`0x0A`). The
repeated-byte fixtures contain exactly the stated number of copies of
the given byte:

```ken
import Data.Binary.Sum
  (bsd_sum, bsd_sum_from, sysv_sum, sysv_total_from, sysv_finish,
   sum_blocks)
import Data.Collections.Derived (list_append)
import Data.Numeric.Nat.Arithmetic (mul)

const two : Nat = Suc (Suc Zero)
const five : Nat = Suc (Suc (Suc two))
const eight : Nat = Suc (Suc (Suc five))
const ten : Nat = mul two five
const sixteen : Nat = mul two eight
const count256 : Nat = mul sixteen sixteen

fn repeat_u8 (byte : UInt8) (count : Nat) : List UInt8 =
  match count {
    Zero ↦ Nil UInt8;
    Suc rest ↦ Cons UInt8 byte (repeat_u8 byte rest)
  }

const empty_input : List UInt8 = Nil UInt8
const abc_lf : List UInt8 = bytes_to_list b"abc\n"
const cba_lf : List UInt8 = bytes_to_list b"cba\n"
const z256 : List UInt8 = repeat_u8 (0x7A : UInt8) count256
const q513 : List UInt8 = repeat_u8 (0x71 : UInt8) (Suc (mul two count256))
const q1000 : List UInt8 = repeat_u8 (0x71 : UInt8) (mul ten (mul ten ten))
const q25 : List UInt8 = repeat_u8 (0x71 : UInt8) (mul five five)
const q1025 : List UInt8 = list_append UInt8 q1000 q25
```

## Six GNU compatibility rows

- spec: §82.1, §82.2 and §82.4.
- promise class: normative compatibility vectors.
- given: evaluate `bsd_sum` and `sysv_sum` on each named input, and
  `sum_blocks` with the byte count and the mode's block size.
- expect:

| Input | BSD checksum | BSD blocks | System V checksum | System V blocks |
| --- | ---: | ---: | ---: | ---: |
| `empty_input` (0 bytes) | 0 | 0 | 0 | 0 |
| `abc_lf` (4 bytes) | 8288 | 1 | 304 | 1 |
| `cba_lf` (4 bytes) | 24671 | 1 | 304 | 1 |
| `z256` (256 bytes) | 65505 | 1 | 31232 | 1 |
| `q513` (513 bytes) | 81 | 1 | 57969 | 2 |
| `q1025` (1025 bytes) | 49 | 2 | 50290 | 3 |

  BSD block size is 1024; System V block size is 512. The corresponding
  displayed checksum fields in §82 are `00000`, `08288`, `24671`,
  `65505`, `00081`, and `00049` for BSD; System V is unpadded.
- measured: the one-shot package checksum and the package block-count
  function on these six finite inputs.
- claimed: these inputs produce the stated integer checksums and rounded-
  up block counts.
- gap: finite vectors do not prove the range, permutation, or least-block
  contracts for every input.
- why: the empty, named text, and repeated-byte vectors cover the exact
  inputs in §82's compatibility table; the lengths distinguish both block
  sizes at 513 and 1025 bytes.

## 1025 `q` whole and split

- spec: §82.1–§82.3.
- promise class: durable invariant.
- given: evaluate these values separately. The split block-count
  arguments sum the two chunk lengths.

```ken
const bsd_q1025_whole : Int = bsd_sum q1025
const bsd_q1025_split : Int =
  bsd_sum_from (bsd_sum_from (0 : Int) q1000) q25
const sysv_q1025_whole : Int = sysv_sum q1025
const sysv_q1025_split : Int =
  sysv_finish
    (sysv_total_from (sysv_total_from (0 : Int) q1000) q25)
const bsd_q1025_whole_blocks : Int = sum_blocks 1024 (1025 : Int)
const bsd_q1025_split_blocks : Int =
  sum_blocks 1024 (add_int (1000 : Int) (25 : Int))
const sysv_q1025_whole_blocks : Int = sum_blocks 512 (1025 : Int)
const sysv_q1025_split_blocks : Int =
  sum_blocks 512 (add_int (1000 : Int) (25 : Int))
```

  Keep the state returned by the first chunk for the second call.
  Finish System V once, after the second chunk. Do not finish or reset
  either checksum between chunks.
- expect: whole and split BSD checksums are both 49; whole and split
  System V checksums are both 50290. `sum_blocks` gives BSD 2 and
  System V 3 for 1025 bytes, including the split count `1000 + 25`.
- measured: the one-shot and carried-state paths on the same 1025-byte
  input, with a nonempty 1000+25 split.
- claimed: carrying each state across the split and finishing System V
  only after the final chunk preserves both checksums and block counts.
- gap: this is one split and one input, not a proof of either general
  chunk-composition law.
- why: the whole and split paths use separate calls with carried state;
  resetting the state, finalizing each chunk, or losing System V's total
  changes the required path.

## Refused checksum changes

### BSD adds before rotating

- spec: §82.1 and §82.4.
- promise class: normative compatibility vector.
- given: the correct `bsd_sum abc_lf` row above, compared with a twin
  that adds each byte to the state before rotating the 16-bit value.
- expect: the correct checksum is 8288 (`08288` as displayed); the
  add-before-rotate twin gives 4144 (`04144`). Refuse equality with 8288
  for the twin.
- controls: the same `abc_lf` input passes with checksum 8288.
- why: the specified rotate-then-add order differs observably from
  add-then-rotate on this input.

### System V discards the high carry

- spec: §82.1 and §82.4.
- promise class: normative compatibility vector.
- given: the correct `sysv_sum q1025` row above, compared with a twin
  that discards the high 16-bit carry in `sysv_finish` instead of folding
  it into the low bits.
- expect: the correct checksum is 50290; the no-carry twin gives 50289.
  Refuse equality with 50290 for the twin.
- controls: the same `q1025` input passes with checksum 50290.
- why: this length's total has a nonzero high 16-bit part, so discarding
  it changes the folded checksum.

### System V reduces the total at each step

- spec: §82.1 and §82.4.
- promise class: durable invariant.
- given: start `sysv_total_from` at `4294967295`, feed the one-byte
  list `[1]`, and apply `sysv_finish` once. Compare with a twin whose
  step adds the byte but omits reduction modulo `4294967296`.
- expect: the specified per-step reduction gives 0; the unreduced twin
  gives 1. Refuse equality with 0 for the twin.
- controls: the correct expression is
  `sysv_finish (sysv_total_from (4294967295 : Int)
    (Cons UInt8 (1 : UInt8) (Nil UInt8)))`.
- why: the correct step wraps `4294967295 + 1` to zero before finishing;
  the unreduced total finishes to one.

## Coverage boundary

The seed covers all six §82 compatibility rows, both whole and split
1025-byte results, and the three named refused twins. These finite
observations do not prove the two Completion laws or the contracted range,
permutation, and least-block properties. The long `0xFF` GNU input in
§82 is cited there as measurement support; this seed uses only its
small step-level witness. No seed, Ken, GNU, official conformance, CI,
publication, or landing execution is claimed.

Clean-room record: first-party §82, the AC-0 ruling, and first-principles
arithmetic only. No external reference or source was consulted.
