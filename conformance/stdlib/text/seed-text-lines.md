# `Data.Text.Lines` conformance seed

These cases are due with the catalog implementation. Evaluate the named
closed values below in the reference interpreter and compare their data
fields, including the Boolean flag and byte order. The table specifies
expected values; it is not a report of execution. Kernel `Refl` over a
literal `Bytes` view would test opacity, not the behavior of these rows.
Byte strings in expected lists denote the corresponding `List UInt8`.
Natural numbers in the table abbreviate `Zero` and `Suc` values.

## stdlib/text/lines-count-chunked

- spec: [§77.1 and §77.4](../../../spec/50-stdlib/77-text-lines.md).
- given: `b"a bc\n"`, fed whole or in two chunks, with a boundary inside
  `bc`; also feed an empty chunk there. For the negative control, reset
  only `in_word` before the second nonempty chunk.
- expect: the whole and both chunked rows produce `MkCounts 1 2 5 False`.
  The reset control must evaluate successfully, but the equality of its
  output with the positive expectation must fail on the word count alone:
  it produces `MkCounts 1 3 5 False`.
- why: the first chunk already counts two words; the flag distinguishes a
  continuation of the second word from a third word. An empty chunk is not
  a separator. Reject value disagreement, not elaboration or evaluation
  failure.

## stdlib/text/lines-classifiers

- spec: [§77.3](../../../spec/50-stdlib/77-text-lines.md#3-byte-classifiers).
- given: every byte value `00` through `FF` as input to both classifiers,
  and the two mixed byte strings in the table.
- expect: the true sets are exactly `{0A}` for `is_newline` and
  `{09, 0A, 0B, 0C, 0D, 20}` for `is_ascii_space`. For a `Bytes`-based
  sweep, evaluate `map UInt8 Bool is_newline` and
  `map UInt8 Bool is_ascii_space` on the view of the ascending bytes and
  check all 256 positions of each result against these literal sets.
- why: missing VT/FF, treating NUL or high bytes as space, or counting CR
  as LF all change an observable result. No text decoding or locale lookup
  is part of the oracle.

## stdlib/text/lines-records-and-head

- spec: [§77.2](../../../spec/50-stdlib/77-text-lines.md#2-records-and-head).
- given: empty input, adjacent LF, CRLF, a nonempty unterminated tail,
  and zero, exact-LF and oversized allowances.
- expect: exact records, including each terminating LF, and exact head
  bytes as listed below. In the mixed-tail case, one record ends before
  the tail, while a larger allowance includes the tail. Output after the
  quota is met must not leak into the result.
- why: dropping LF, appending an empty tail after LF, dropping a nonempty
  tail, or emitting one record too many changes an expected value.

## stdlib/text/lines-head-chunked

- spec: [§77.2.1 and §77.4](../../../spec/50-stdlib/77-text-lines.md).
- given: `n = 1` on chunks `b"ab"`, `b"c\nd\n"`, and then `b"e\n"`.
  Pass the remaining allowance after each step; the last chunk is a
  zero-state control, not an instruction for a reader to fetch it.
- expect: emissions of `b"ab"`, `b"c\n"`, then empty, with remaining
  allowances `1`, `0`, `0`. Appending the first two emissions gives exactly
  `head_list 1` on the concatenation of the first two inputs, `b"abc\n"`.
  With quota `2`, the step on `b"ab\nc"` emits the full chunk and owes `1`;
  an empty chunk at quota `1` emits nothing and still owes `1`.
- why: pins emission before seeing LF, decrement only on LF, stopping
  within a chunk, and no emission once quota is exhausted. These are pure
  step checks, not measurements of I/O or a reader's stop behavior.

## Evaluated inputs

```ken
import Data.Text.Lines
  (Counts,
    MkCounts,
    counts_zero,
    count_bytes,
    lines,
    head_list,
    head_bytes,
    HeadStep,
    MkHeadStep,
    head_step)

import Data.Collections.Derived (list_append)

const one : Nat = Suc Zero

const two : Nat = Suc one

const five : Nat = Suc (Suc (Suc two))

const whole : Counts = count_bytes counts_zero b"a bc\n"

const first : Counts = count_bytes counts_zero b"a b"

const split_count : Counts = count_bytes first b"c\n"

const empty_chunk_count : Counts = count_bytes (count_bytes first b"") b"c\n"

const reset_count : Counts =
  match first {
    MkCounts l w b _ ↦ count_bytes (MkCounts l w b False) b"c\n"
  }

const counted_tail : Counts = count_bytes counts_zero b"a\nb"

const counted_binary : Counts = count_bytes counts_zero 0x[00090a0b0c0d2080ff]

const empty_records : List (List UInt8) = lines b""

const adjacent_records : List (List UInt8) = lines b"\n\n"

const crlf_records : List (List UInt8) = lines b"a\r\nb"

const tail_records : List (List UInt8) = lines b"a\nb"

const head_zero : Bytes = head_bytes Zero b"a\nb\n"

const head_one : Bytes = head_bytes one b"a\nb\n"

const head_one_with_tail : Bytes = head_bytes one b"a\nb"

const head_oversized : Bytes = head_bytes five b"a\nb"

const step_first : HeadStep = head_step one (bytes_to_list b"ab")

const step_second : HeadStep =
  match step_first {
    MkHeadStep _ remaining ↦ head_step remaining (bytes_to_list b"c\nd\n")
  }

const step_exhausted : HeadStep =
  match step_second {
    MkHeadStep _ remaining ↦ head_step remaining (bytes_to_list b"e\n")
  }

const joined_head : List UInt8 =
  match step_first {
    MkHeadStep first_emitted _ ↦
      match step_second {
        MkHeadStep second_emitted _ ↦ list_append UInt8 first_emitted second_emitted
      }
  }

const whole_head : List UInt8 = head_list one (bytes_to_list b"abc\nd\n")

const step_tail : HeadStep = head_step two (bytes_to_list b"ab\nc")

const step_empty : HeadStep = head_step one (bytes_to_list b"")
```

| Evaluated value | Expected result |
| --- | --- |
| `whole`, `split_count`, `empty_chunk_count` | `MkCounts 1 2 5 False` |
| `first` | `MkCounts 0 2 3 True` |
| `reset_count` | `MkCounts 1 3 5 False`, not `MkCounts 1 2 5 False` |
| `counted_tail` | `MkCounts 1 2 3 True` |
| `counted_binary` | `MkCounts 1 2 9 True` |
| `empty_records` | `[]` |
| `adjacent_records` | `[b"\n", b"\n"]` |
| `crlf_records` | `[b"a\r\n", b"b"]` |
| `tail_records` | `[b"a\n", b"b"]` |
| `head_zero` | `b""` |
| `head_one`, `head_one_with_tail` | `b"a\n"` |
| `head_oversized` | `b"a\nb"` |
| `step_first` | `MkHeadStep b"ab" 1` |
| `step_second` | `MkHeadStep b"c\n" 0` |
| `step_exhausted` | `MkHeadStep b"" 0` |
| `joined_head`, `whole_head` | `b"abc\n"` |
| `step_tail` | `MkHeadStep b"ab\nc" 1` |
| `step_empty` | `MkHeadStep b"" 1` |

The value rows do not prove the generic Completion laws. In particular,
the chunked examples are finite controls for the state transitions, not
proofs of independence from arbitrary chunking.

## stdlib/text/lines-completion-law-clients

- spec: [§77.4](../../../spec/50-stdlib/77-text-lines.md#4-completion-laws).
- given: a separate client importing and applying each of the five public
  laws to open arguments at its stated result type. The two local functions
  name the match expressions in §77.4; they are not imports or new exports.
- expect: the client checks against the complete `Data.Text.Lines` package.
  The `head_prefix` client returns the full suffix witness, with its append
  equation, LF count and boundary proof.
- why: a missing, renamed or incompatibly typed law breaks its import or
  application even if the closed value cases still pass. This is a public
  API check; it does not replace checking the provider's law bodies or
  comparing the evaluated rows above.

```ken
import Data.Text.Lines
  (Counts,
    count_bytes,
    count_list,
    counts_zero,
    counts_lines,
    split_lines,
    head_list,
    is_newline,
    HeadStep,
    MkHeadStep,
    head_step,
    lines_concat,
    line_count_newlines,
    count_chunked,
    head_prefix,
    head_chunked)

import Data.Collections.Derived (list_append, list_concat, filter, reverse)

import Data.Collections.List (length)

import Data.Numeric.Nat.Order (min)

import Core.Classes.LawfulClasses (IsTrue)

fn head_boundary (n : Nat) (xs : List UInt8) (rest : List UInt8) : Bool =
  match n {
    Zero ↦ True;
    Suc _ ↦
      match rest {
        Nil ↦ True;
        Cons _ _ ↦
          match reverse UInt8 (head_list n xs) {
            Nil ↦ False;
            Cons last _ ↦ is_newline last
          }
      }
  }

fn head_emissions (n : Nat) (a : List UInt8) (b : List UInt8) : List UInt8 =
  match head_step n a {
    MkHeadStep emitted remaining ↦
      match head_step remaining b {
        MkHeadStep next _ ↦ list_append UInt8 emitted next
      }
  }

theorem use_lines_concat
      (xs : List UInt8)
    : Equal (List UInt8) (list_concat UInt8 (split_lines xs)) xs =
  lines_concat xs

theorem use_line_count_newlines
      (xs : List UInt8)
    : Equal Nat
        (counts_lines (count_list counts_zero xs))
        (length UInt8 (filter UInt8 is_newline xs)) =
  line_count_newlines xs

theorem use_count_chunked
      (c : Counts) (a : Bytes) (b : Bytes)
    : Equal Counts (count_bytes (count_bytes c a) b) (count_bytes c (bytes_concat a b)) =
  count_chunked c a b

fn use_head_prefix
      (n : Nat) (xs : List UInt8)
    : (rest : List UInt8) × (joins : Equal
          (List UInt8)
          (list_append UInt8 (head_list n xs) rest)
          xs) × (lf_count : Equal
          Nat
          (length UInt8 (filter UInt8 is_newline (head_list n xs)))
          (min n (length UInt8 (filter UInt8 is_newline xs)))) × IsTrue
        (head_boundary n xs rest) =
  head_prefix n xs

theorem use_head_chunked
      (n : Nat) (a : List UInt8) (b : List UInt8)
    : Equal (List UInt8) (head_emissions n a b) (head_list n (list_append UInt8 a b)) =
  head_chunked n a b
```

## stdlib/text/lines-tail-chunked

- spec: [§77.2.3](../../../spec/50-stdlib/77-text-lines.md#23-chunked-tail)
  and `tail_chunked` in §77.4.
- given: `n = 2` on `b"a\nb\nc"` whole, and on `b"a\nb"` then `b"\nc"`.
  The refused twin keeps the complete records but clears the pending
  partial before the second chunk.
- expect: both positive rows evaluate to `b"b\nc"`. The twin evaluates
  successfully to `b"\nc"` and must fail comparison with `b"b\nc"`.
- why: `b` must carry across the boundary to form `b"b\n"`; the final
  unterminated `c` is a record and takes one of the two slots. The twin
  must fail on the resulting bytes, not on an import or evaluation error.

Evaluate this block independently of the earlier cases:

```ken
import Data.Text.Lines (MkTailState, TailState, tail_finish, tail_list, tail_start, tail_step)

const two : Nat = Suc (Suc Zero)

const first_tail_chunk : List UInt8 = bytes_to_list b"a\nb"

const second_tail_chunk : List UInt8 = bytes_to_list b"\nc"

const after_first : TailState = tail_step two tail_start first_tail_chunk

const whole_tail : List UInt8 = tail_list two (bytes_to_list b"a\nb\nc")

const split_tail : List UInt8 = tail_finish two (tail_step two after_first second_tail_chunk)

const dropped_pending : TailState =
  match after_first {
    MkTailState done _ ↦ MkTailState done (Nil UInt8)
  }

const split_tail_without_pending : List UInt8 =
  tail_finish two (tail_step two dropped_pending second_tail_chunk)
```

| Evaluated value | Expected result |
| --- | --- |
| `whole_tail`, `split_tail` | `b"b\nc"` |
| `split_tail_without_pending` | `b"\nc"`, unequal to `b"b\nc"` |
