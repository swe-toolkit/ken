# `Data.Text.Unexpand` conformance seed

Format: [conformance case format](../../README.md).
Spec: [§81](../../../spec/50-stdlib/81-tab-unexpansion.md).
Frames: SPEC-DATA-TEXT-UNEXPAND AC-2 (Architect rulings
`evt_5pq16e7zad62m`, `evt_5brh5fwtgqhw8`, `evt_5xwvgn8mr23ze`, and
`evt_3xddygwwnw8zw`) and CAT-DATA-TEXT-EXPAND-TAB-COST AC-3/AC-4/AC-6
(line-start ruling `evt_5f3p9ccedzhx3`).

These are authored byte expectations, not execution results. `.` in the
spec's worked rows denotes SP, `T` denotes HT, `B` denotes BS, `R` denotes
CR, and `/` denotes LF. In the code and expected values below, byte
strings use exact escapes. No CLI parsing or I/O is in scope.

## stdlib/text/unexpand-measured-observations

- spec: §81.1–§81.4.
- promise: normative compatibility vectors; the outputs are the measured
  GNU 9.7 byte behavior fixed by §81.
- given: evaluate the listed inputs with the stated `all` and spacing
  arguments. Default means `all = False`, spacing eight. `-a` means
  `all = True`, spacing eight. A single `-t N` means `all = True` and
  spacing N.
- expect: exact output bytes in the table. In particular, the BS row
  `abcdB.....x` yields `abcdBTTx`, also measured on GNU 9.7; it is not
  omitted from the seed.
- why: the rows jointly pin default leading-only mode, fixed stops,
  single-blank handling, HT absorption, BS/CR/LF column behavior, and EOF
  flushing. The rows are finite observations, not proofs of the Completion
  laws.

| Mode | Input bytes | Expected output bytes |
| --- | --- | --- |
| default | `b"    a       b\n"` | `b"    a       b\n"` |
| default | `b"        x\n"` | `b"\tx\n"` |
| default | `b"         x\n"` | `b"\t x\n"` |
| default | `b"       "` | `b"       "` |
| `-t 4` | `b"abc d"` | `b"abc d"` |
| `-t 4` | `b"abc  x"` | `b"abc\t x"` |
| `-t 4` | `b"abc \tx"` | `b"abc\t\tx"` |
| `-t 1` | `b"a b"` | `b"a b"` |
| `-t 1` | `b"  x"` | `b"\t\tx"` |
| default | `b"  \tx\n"` | `b"\tx\n"` |
| `-t 4` | `b"       \tx\n"` | `b"\t\tx\n"` |
| `-a` | `b"a\rb      c"` | `b"a\rb\t c"` |
| `-a` | `b"    a       b\n"` | `b"    a\t    b\n"` |
| `-t 4` | `b"ab\x08   x"` | `b"ab\x08\tx"` |
| `-t 4` | `b"abcd\x08     x"` | `b"abcd\x08\t\tx"` |
| `-t 4` | `b"abc "` | `b"abc "` |
| `-t 4` | `b"abc \n"` | `b"abc \n"` |

## stdlib/text/unexpand-round-trip

- spec: §81.3 L1 and §81.4.
- promise: normative compatibility vectors for these fixed byte inputs;
  the finite round-trip observations do not prove L1 or its seven
  classifier premises.
- given: compare `expand_list False N` of each unexpanded output with
  `expand_list False N` of its input. Use the default-mode row
  `b"        x\n"` at width eight and the BS discriminator
  `b"abcd\x08     x"` at width four (`all = True` for unexpand).
- expect: both sides of the default comparison are
  `b"        x\n"`. Both sides of the BS comparison are
  `b"abcd\x08     x"`; its unexpanded form is
  `b"abcd\x08\t\tx"`.
- refused twin: on the default row, drop the nonblank `x` while retaining
  the converted HT. The result `b"\t\n"` expands to `b"        \n"`,
  unequal to the same input's expanded bytes `b"        x\n"`.
- why: round-trip equality alone would allow identity; the measured output
  rows above independently pin the conversion bytes. The BS case confirms
  the chapter's no-hypothesis round trip on the measured
  `abcdB.....x` discriminator.

## stdlib/text/unexpand-held-blanks-across-chunk

- spec: §81.2 L3 and §81.4, `drop_held_at_split`.
- promise: durable state-carry invariant at the named chunk boundary.
- given: at width four with `all = True`, feed `b"abc "`, then feed
  `b"d"` with the first step's returned state. Finish only after the
  second step. At the boundary the first step has emitted `b"abc"` and
  carries one held SP.
- expect: whole input `b"abc d"` and the carried split both produce
  `b"abc d"`.
- refused twin: preserve the first emissions but zero only the held
  count before the second feed, retaining the §80 state and `p`. It
  produces `b"abcd"`, unequal to the same expected bytes. The comparison
  must fail on byte disagreement, not on import, checking, or evaluation.
- why: the single blank reaches stop four and remains pending until the
  following nonblank flushes it; resetting `h` loses that byte.

## stdlib/text/unexpand-single-blank

- spec: §81.3 L5 and §81.4, `convert_single_before_nonblank` and
  `never_convert_held_single`.
- promise: normative compatibility vectors with one-axis refused twins.
- given: at `-t 4`, evaluate `b"abc d"` and `b"abc  x"`. In the latter,
  after `abc`, the reachable state is column three, `l = False`, `h = 0`,
  `p = False`; `-t 4` sets `all = True`.
- expect: `b"abc d"` stays unchanged. `b"abc  x"` becomes
  `b"abc\t x"`. The first SP's §80 call is exactly the L5 `first`
  premise, returning column four and preserving leading `False`; the
  second SP is still eligible because `all = True`.
- refused twins: converting the single SP before `d` produces
  `b"abc\td"`, not `b"abc d"`. Never converting the held single in the
  `abc..x` row produces `b"abc  x"`, not `b"abc\t x"`. Each twin must
  disagree with the same fixed positive output, not fail to check or run.
- why: the first pair refuses conversion of every single blank before a
  nonblank; the second pins L5's held-single prefix when the incoming
  leading flag is false. Both share the same reachable column boundary.

## stdlib/text/unexpand-cr-and-leading-mode

- spec: §81.1 L2/L8 and §81.4, `reset_cr_column` and `always_all`.
- promise: normative compatibility vectors with one-axis refused twins.
- given: evaluate `b"a\rb      c"` at `-a` and
  `b"    a       b\n"` in default mode.
- expect: the CR row yields `b"a\rb\t c"`; after `a` and CR the
  carried §80 state has column two, `leading = False`, and `to_stop = 6`
  at width eight. Observe the cache through `expand_on_stop`, first
  at the carried state and again after six ordinary advances. The
  default-mode row is unchanged.
- refused twins: resetting the column and its cache on CR yields
  `b"a\rb      c"`, unequal to the CR row's expected output. Enabling
  all-blank conversion after the leading `a` yields
  `b"    a\t    b\n"`, unequal to the default-mode row. Compare the
  complete byte outputs; a failure to check or evaluate is not a refusal.
- why: CR advances the §80 column rather than resetting it, while default
  mode stops converting after the first nonblank.

## stdlib/text/unexpand-width-one-and-absorption

- spec: §81.1 L4/L6/L7 and §81.4, `hold_through_stops`, `identity`,
  `omit_held_single_ht`, `flush_held_single_as_sp`, and
  `ht_does_not_absorb`.
- promise: normative compatibility vectors with named refused twins.
- given: at `-t 1`, evaluate `b"  x"` and `b"a  x"`; at default width
  eight, evaluate `b"        x\n"` and `b"  \tx\n"`.
- expect: `b"  x"` becomes `b"\t\tx"` by converting each SP at its stop.
  After `a`, the first SP is held and the second emits both HTs, giving
  `b"a\t\tx"`. Eight leading blanks before `x` become `b"\tx\n"`;
  two blanks before an input HT also become `b"\tx\n"`.
- refused twins: holding through the width-one stop yields `b"  x"`;
  identity on the eight-blank row yields `b"        x\n"`; omitting the
  held-single HT on `b"a  x"` yields `b"a\tx"`; flushing that held SP
  as SP yields `b"a \tx"`; failing to absorb pending blanks before the
  HT yields `b"  \tx\n"`. Each output differs from its row's positive
  bytes.
- why: these controls separately pin the held-count bound, actual
  conversion, both emissions in the width-one held-single case, and the
  HT absorption rule. The direct output comparison catches the
  no-absorption twin even though its expansion would be the same.

## stdlib/text/unexpand-width-one-line-start

- spec: §81.1 rules (b) and (e), §81.4, and AC-6.
- promise: width-one GNU 9.7 byte parity at input start and after LF,
  without treating BS as a line break.
- given: at width one evaluate `b" x"` and `b"\n "` in both modes.
  With `all = True` also evaluate `b"a\x08 x"`. The first-only rows
  call the pure operation with `all = False`; they do not add a client
  flag.
- expect: both modes produce `b"\tx"` and `b"\n\t"`, respectively.
  The BS row stays `b"a\x08 x"`.
- refused twins: clearing the initial flag gives `b" x"`; clearing
  the post-LF flag gives `b"\n "` at EOF; keying the flag on a return
  to column zero instead of LF gives `b"a\x08\tx"` in all mode.
- why: the first SP reaches a stop at width one. LF restores `p`;
  BS clamps the column back to zero but clears `p`. The existing
  two-leading-SP row alone does not distinguish the old start flag.

## stdlib/text/unexpand-zero-spacing

- spec: §81.2 and §81.4 L4/L6.
- promise: durable package-totality invariant; the CLI's rejection of
  `-t 0` is a separate client boundary.
- given: call `unexpand_list True Zero` on `b"  x"`.
- expect: `b"\t\tx"`, the same package behavior as effective spacing
  one. This does not authorize the client to accept `-t 0`.
- why: the effective width is one, so each leading SP reaches a stop and
  converts on its own, including at line start.

Evaluate the named closed values in the reference interpreter once the
provider is available, and compare full `List UInt8` outputs. Mutant rows
are alternate behaviors to refuse against the same positive byte
expectations, not errors or evaluation failures. The cases are finite
observations; they do not prove §81's Completion laws, and no seed or
official-conformance execution is claimed here.

```ken
import Data.Text.Expand
  (ExpandState, MkExpandStep, expand_column, expand_leading, expand_on_stop, expand_step, expand_list)
import Data.Text.Unexpand
  (UnexpandState, MkUnexpandState, UnexpandStep, MkUnexpandStep,
    unexpand_start, unexpand_step, unexpand_finish, unexpand_list)
import Data.Collections.Derived (list_append)

const width_one : Nat = Suc Zero
const width_two : Nat = Suc width_one
const width_four : Nat = Suc (Suc (Suc (Suc Zero)))
const width_eight : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))

const row_01 : List UInt8 = unexpand_list False width_eight (bytes_to_list b"    a       b\n")
const row_02 : List UInt8 = unexpand_list False width_eight (bytes_to_list b"        x\n")
const row_03 : List UInt8 = unexpand_list False width_eight (bytes_to_list b"         x\n")
const row_04 : List UInt8 = unexpand_list False width_eight (bytes_to_list b"       ")
const row_05 : List UInt8 = unexpand_list True width_four (bytes_to_list b"abc d")
const row_06 : List UInt8 = unexpand_list True width_four (bytes_to_list b"abc  x")
const row_07 : List UInt8 = unexpand_list True width_four (bytes_to_list b"abc \tx")
const row_08 : List UInt8 = unexpand_list True width_one (bytes_to_list b"a b")
const row_09 : List UInt8 = unexpand_list True width_one (bytes_to_list b"  x")
const row_10 : List UInt8 = unexpand_list False width_eight (bytes_to_list b"  \tx\n")
const row_11 : List UInt8 = unexpand_list True width_four (bytes_to_list b"       \tx\n")
const row_12 : List UInt8 = unexpand_list True width_eight (bytes_to_list b"a\rb      c")
const row_13 : List UInt8 = unexpand_list True width_eight (bytes_to_list b"    a       b\n")
const row_14 : List UInt8 = unexpand_list True width_four (bytes_to_list b"ab\x08   x")
const row_15 : List UInt8 = unexpand_list True width_four (bytes_to_list b"abcd\x08     x")
const row_16 : List UInt8 = unexpand_list True width_four (bytes_to_list b"abc ")
const row_17 : List UInt8 = unexpand_list True width_four (bytes_to_list b"abc \n")
const width_one_held_single : List UInt8 =
  unexpand_list True width_one (bytes_to_list b"a  x")

const width_one_start_all : List UInt8 =
  unexpand_list True width_one (bytes_to_list b" x")
const width_one_start_first : List UInt8 =
  unexpand_list False width_one (bytes_to_list b" x")
const width_one_after_lf_all : List UInt8 =
  unexpand_list True width_one (bytes_to_list b"\n ")
const width_one_after_lf_first : List UInt8 =
  unexpand_list False width_one (bytes_to_list b"\n ")
const width_one_after_bs : List UInt8 =
  unexpand_list True width_one (bytes_to_list b"a\x08 x")

const zero_width_row : List UInt8 = unexpand_list True Zero (bytes_to_list b"  x")

const rt_default_output : List UInt8 =
  expand_list False width_eight
    (unexpand_list False width_eight (bytes_to_list b"        x\n"))
const rt_default_input : List UInt8 =
  expand_list False width_eight (bytes_to_list b"        x\n")
const rt_bs_output : List UInt8 =
  expand_list False width_four
    (unexpand_list True width_four (bytes_to_list b"abcd\x08     x"))
const rt_bs_input : List UInt8 =
  expand_list False width_four (bytes_to_list b"abcd\x08     x")

fn held_count (step : UnexpandStep) : Nat =
  match step {
    MkUnexpandStep emitted (MkUnexpandState e h p) ↦ h
  }

const split_prefix : UnexpandStep =
  unexpand_step True width_four unexpand_start (bytes_to_list b"abc ")

const held_after_split_prefix : Nat = held_count split_prefix

fn drop_held (state : UnexpandState) : UnexpandState =
  match state {
    MkUnexpandState e h p ↦ MkUnexpandState e Zero p
  }

fn split_output (carry : UnexpandState → UnexpandState) : List UInt8 =
  match unexpand_step True width_four unexpand_start (bytes_to_list b"abc ") {
    MkUnexpandStep first_bytes state ↦
      match unexpand_step True width_four (carry state) (bytes_to_list b"d") {
        MkUnexpandStep second_bytes final_state ↦
          list_append UInt8
            (list_append UInt8 first_bytes second_bytes)
            (unexpand_finish final_state)
      }
  }

const whole_chunk_row : List UInt8 =
  unexpand_list True width_four (bytes_to_list b"abc d")
const carried_chunk_row : List UInt8 = split_output (λstate. state)
const dropped_held_chunk_twin : List UInt8 = split_output drop_held

fn carried_expand_state (step : UnexpandStep) : ExpandState =
  match step {
    MkUnexpandStep emitted (MkUnexpandState e h p) ↦ e
  }

const cr_state_step : UnexpandStep =
  unexpand_step True width_eight unexpand_start (bytes_to_list b"a\r")
const after_a_cr : ExpandState = carried_expand_state cr_state_step
const after_a_cr_column : Nat = expand_column after_a_cr
const after_a_cr_leading : Bool = expand_leading after_a_cr
const after_a_cr_on_stop : Bool = expand_on_stop after_a_cr

const after_a_cr_six_later_on_stop : Bool =
  match expand_step False width_eight after_a_cr (bytes_to_list b"xxxxxx") {
    MkExpandStep emitted state ↦ expand_on_stop state
  }
```

| Evaluated value | Expected observation |
| --- | --- |
| `row_01` | `b"    a       b\n"` |
| `row_02` | `b"\tx\n"` |
| `row_03` | `b"\t x\n"` |
| `row_04` | `b"       "` |
| `row_05` | `b"abc d"` |
| `row_08` | `b"a b"` |
| `row_06` | `b"abc\t x"` |
| `row_07` | `b"abc\t\tx"` |
| `row_09` | `b"\t\tx"` |
| `row_10` | `b"\tx\n"` |
| `row_11` | `b"\t\tx\n"` |
| `row_12` | `b"a\rb\t c"` |
| `row_13` | `b"    a\t    b\n"` |
| `row_14` | `b"ab\x08\tx"` |
| `row_15` | `b"abcd\x08\t\tx"` |
| `row_16` | `b"abc "` |
| `row_17` | `b"abc \n"` |
| `width_one_held_single` | `b"a\t\tx"` |
| `width_one_start_all`, `width_one_start_first` | both `b"\tx"` |
| `width_one_after_lf_all`, `width_one_after_lf_first` | both `b"\n\t"` |
| `width_one_after_bs` | `b"a\x08 x"` |
| `zero_width_row` | `b"\t\tx"` |
| `rt_default_output`, `rt_default_input` | both `b"        x\n"` |
| `rt_bs_output`, `rt_bs_input` | both `b"abcd\x08     x"` |
| `held_after_split_prefix` | `width_one` |
| `whole_chunk_row`, `carried_chunk_row` | both `b"abc d"` |
| `dropped_held_chunk_twin` | `b"abcd"`, unequal to `b"abc d"` |
| `after_a_cr_column` | `width_two` |
| `after_a_cr_leading`, `after_a_cr_on_stop` | both `False` |
| `after_a_cr_six_later_on_stop` | `True` |

The exact vectors and their stopped columns are fixed by §81.4. No
upstream source, production implementation, or prototype text is part of the
case or its expected-output derivation.
