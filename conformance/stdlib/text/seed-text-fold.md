# `Data.Text.Fold` conformance seed

Format: [conformance case format](../../README.md).
Spec: [§79](../../../spec/50-stdlib/79-byte-folding.md).
Frame: SPEC-DATA-TEXT-FOLD AC-2 and Architect ruling `evt_4k0n2ez7j2d0r`.

These are authored expectations, not executed results. All rows set
`at_blanks` to `True`. The expected byte strings denote exact `List UInt8`
values, with `\n` denoting LF, `\t` denoting HT, and `\x0B` denoting VT.

## stdlib/text/fold-carries-pending

- spec: §79.1–§79.3 and §79.5.
- given: at width four, feed `b"ab  cdefgh"` once, or feed `b"ab  c"`
  and then `b"defgh"`. Append `fold_finish` once, after the last feed.
- expect: both feeds and `fold_list` give `b"ab  \ncdef\ngh"`. The first
  split feed emits `b"ab  \n"` and carries `b"c"`; it does not finish it.
- refused twin: preserve the first emissions but replace only the
  state entering the second feed with `fold_start`. The resulting bytes
  are `b"ab  \ndefg\nh"`, unequal to the same expected bytes. Refuse the
  comparison, not the client: an import, check, or evaluation failure
  is not evidence of a byte mismatch.
- why: carrying the pending `c` makes the next full segment `cdef`,
  whereas dropping `c` lets the second chunk fill it with `defg`.

## stdlib/text/fold-ht-not-vt

- spec: §79.1–§79.2 and §79.5.
- given: at width four, `b"ab\tcdefgh"` and `b"ab\x0Bcdefgh"`.
- expect: `b"ab\t\ncdef\ngh"` and `b"ab\x0Bc\ndefg\nh"`, respectively.
- why: HT in the first four bytes supplies a cut and stays on the left
  of the inserted LF. VT is not a blank, so the second row takes all
  four bytes before breaking. Using the wider ASCII-space classifier
  would break after VT, leaving `c` on the wrong side.

## stdlib/text/fold-leading-blank

- spec: §79.1–§79.2 and §79.5.
- given: at width five, `b" abcdefg"`.
- expect: `b" \nabcde\nfg"`.
- why: the only blank in the first five bytes is at offset zero. That
  is a one-byte prefix, not a missing blank. Treating zero as absent
  would yield `b" abcd\nefg"` via the width fallback.

Evaluate the named closed values below and compare the full outputs to
fixed byte strings. These finite observations are not proofs of the
Completion laws.

```ken
import Data.Text.Fold
  (FoldState, FoldStep, MkFoldStep, fold_start, fold_step, fold_finish, fold_list)

import Data.Collections.Derived (list_append)

const width_four : Nat = Suc (Suc (Suc (Suc Zero)))

const width_five : Nat = Suc width_four

fn finish_step (step : FoldStep) : List UInt8 =
  match step {
    MkFoldStep emitted state ↦ list_append UInt8 emitted (fold_finish state)
  }

fn finish_split (carry : FoldState → FoldState) : List UInt8 =
  match fold_step True width_four fold_start (bytes_to_list b"ab  c") {
    MkFoldStep first_bytes state ↦
      list_append
        UInt8
        first_bytes
        (finish_step (fold_step True width_four (carry state) (bytes_to_list b"defgh")))
  }

const whole_fold : List UInt8 =
  finish_step (fold_step True width_four fold_start (bytes_to_list b"ab  cdefgh"))

const split_fold : List UInt8 = finish_split (λs. s)

const record_fold : List UInt8 = fold_list True width_four (bytes_to_list b"ab  cdefgh")

const dropped_pending_fold : List UInt8 = finish_split (λs. fold_start)

const ht_fold : List UInt8 = fold_list True width_four (bytes_to_list b"ab\tcdefgh")

const vt_fold : List UInt8 = fold_list True width_four (bytes_to_list b"ab\x0Bcdefgh")

const leading_blank_fold : List UInt8 = fold_list True width_five (bytes_to_list b" abcdefg")
```

| Evaluated value | Expected result |
| --- | --- |
| `whole_fold`, `split_fold`, `record_fold` | `b"ab  \ncdef\ngh"` |
| `dropped_pending_fold` | `b"ab  \ndefg\nh"`, unequal to `b"ab  \ncdef\ngh"` |
| `ht_fold` | `b"ab\t\ncdef\ngh"` |
| `vt_fold` | `b"ab\x0Bc\ndefg\nh"` |
| `leading_blank_fold` | `b" \nabcde\nfg"` |
