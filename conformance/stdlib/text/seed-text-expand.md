# `Data.Text.Expand` conformance seed

Format: [conformance case format](../../README.md).
Spec: [§80](../../../spec/50-stdlib/80-tab-expansion.md).
Frames: SPEC-DATA-TEXT-EXPAND AC-2 (Architect ruling `evt_sk2358b0ky3n`)
and CAT-DATA-TEXT-EXPAND-TAB-COST AC-3/AC-4 (joint spec and catalog cut).

These are authored expectations, not executed results. All rows use tab
spacing four. The byte notation uses `\x08` for BS, `\r` for CR, and `\t`
for HT. Spaces inside the quoted output are SP bytes.

## stdlib/text/expand-carries-column

- spec: §80.1–§80.3 and §80.5.
- given: with `initial = False`, feed `b"a\x08b\tc"` once or feed
  `b"a\x08b"` followed by `b"\tc"` with the returned state.
- expect: both produce `b"a\x08b   c"`. The first split feed emits
  `b"a\x08b"` and leaves column one with `to_stop = 3`: `a` advances,
  BS backs up, and `b` advances again.
- refused twin: reset the column and its cache to zero before the second
  feed, preserving `leading`. It produces `b"a\x08b    c"`, which must
  fail the same byte comparison.
- why: the next stop is three columns away at column one, but four
  columns away at the reset column zero.

## stdlib/text/expand-carriage-return-advances

- spec: §80.1–§80.3 and §80.5.
- given: with `initial = False`, expand `b"ab\rc\td"`. Also give CR
  its own single-byte step between the prefix `b"ab"` and suffix
  `b"c\td"`, carrying state at both boundaries.
- expect: both produce `b"ab\rc    d"`. CR is copied and advances the
  column to three with `to_stop = 1`; `c` advances it to four, so HT
  advances to eight.
- refused twin: copy CR as before but replace its returned column and
  cache with zero, preserving `leading`. It produces `b"ab\rc   d"`,
  which must fail the same comparison.
- why: the CR transition advances the column; it does not reset it like
  LF. The carried control uses the same explicit CR step as the twin.

## stdlib/text/expand-initial-only

- spec: §80.1–§80.2 and §80.5.
- given: expand `b"\ta\tb"` with `initial = True` (`-i`).
- expect: `b"    a\tb"`.
- why: the first HT expands at column zero. The `a` clears the leading
  flag, so the second HT stays an input byte rather than expanding to
  three more spaces.

Compare each full output to its fixed expected bytes. The refused twins
must produce the alternate bytes listed below and disagree with the
same positive expectation, not fail import, checking, or evaluation.
These finite cases do not prove the Completion laws.

```ken
import Data.Text.Expand
  (ExpandState, MkExpandState, ExpandStep, MkExpandStep, expand_start, expand_step, expand_list)

import Data.Collections.Derived (list_append)

const spacing : Nat = Suc (Suc (Suc (Suc Zero)))

fn reset_column (s : ExpandState) : ExpandState =
  match s {
    MkExpandState column to_stop leading ↦ MkExpandState Zero Zero leading
  }

fn continue_expand
      (carry : ExpandState → ExpandState) (first : ExpandStep) (suffix : Bytes)
    : List UInt8 =
  match first {
    MkExpandStep before s ↦
      match expand_step False spacing (carry s) (bytes_to_list suffix) {
        MkExpandStep after _ ↦ list_append UInt8 before after
      }
  }

const bs_whole : List UInt8 = expand_list False spacing (bytes_to_list b"a\x08b\tc")

const through_b : ExpandStep = expand_step False spacing expand_start (bytes_to_list b"a\x08b")

const bs_carried : List UInt8 = continue_expand (λs. s) through_b b"\tc"

const bs_reset : List UInt8 = continue_expand reset_column through_b b"\tc"

fn expand_at_cr (carry : ExpandState → ExpandState) : List UInt8 =
  match expand_step False spacing expand_start (bytes_to_list b"ab") {
    MkExpandStep before s ↦
      list_append
        UInt8
        before
        (continue_expand carry (expand_step False spacing s (bytes_to_list b"\r")) b"c\td")
  }

const cr_whole : List UInt8 = expand_list False spacing (bytes_to_list b"ab\rc\td")

const cr_carried : List UInt8 = expand_at_cr (λs. s)

const cr_reset : List UInt8 = expand_at_cr reset_column

const initial_only : List UInt8 = expand_list True spacing (bytes_to_list b"\ta\tb")
```

| Value | Expected observation |
| --- | --- |
| `bs_whole`, `bs_carried` | `b"a\x08b   c"` |
| `bs_reset` | `b"a\x08b    c"`, unequal to `b"a\x08b   c"` |
| `cr_whole`, `cr_carried` | `b"ab\rc    d"` |
| `cr_reset` | `b"ab\rc   d"`, unequal to `b"ab\rc    d"` |
| `initial_only` | `b"    a\tb"` |
