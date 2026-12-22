# 81. Converting blanks to tabs at fixed stops

> **Status: DRAFT v0 (SPEC-DATA-TEXT-UNEXPAND).** This chapter contracts
> `Data.Text.Unexpand`; the catalog implementation and checked Completion
> laws are a separate delivery.

`Data.Text.Unexpand` belongs in `catalog/packages/Data/Text/Unexpand.ken.md`.
It specifies the pure byte operation behind `LC_ALL=C unexpand [-a] [-t N]`
for `examples/unexpand`. It depends on [§80](80-tab-expansion.md), not the
other way around. Unlike expansion, this operation holds spaces across
chunk boundaries and must finish at EOF.

## 1. State and byte transitions

```ken
pub const unexpand_ht : UInt8 = (9 : UInt8)

pub data UnexpandState = MkUnexpandState ExpandState Nat Bool
export MkUnexpandState
pub const unexpand_start : UnexpandState = MkUnexpandState expand_start Zero True

pub data UnexpandStep = MkUnexpandStep (List UInt8) UnexpandState
export MkUnexpandStep

pub fn unexpand_byte (all : Bool) (tab_size : Nat) (s : UnexpandState) (b : UInt8) : UnexpandStep
```

`unexpand_ht` is ASCII HT, `0x09`. Import `expand_sp` (ASCII SP, `0x20`)
from `Data.Text.Expand`; there is no second SP constant. Test input HT with
§80's `is_tab` and input SP with `uint8_deceq_eq b expand_sp`. Use
`uint8_deceq_sound` to turn a successful SP test into
`Equal UInt8 b expand_sp`. Both equality operations are from
`Core.Classes.LawfulClasses`. A blank here is SP or HT, not the wider ASCII
whitespace class. Test SP first; an input that is not SP is tested for HT.
The HT branch uses both outcomes. At the byte level the two tests classify
distinct bytes.

`MkUnexpandState e h p` stores the §80 state `e` for the input consumed,
the number `h` of held SPs, and a flag `p` that is true if the previous
input byte was a blank or no byte of the current line has been consumed
(start of input or just after LF). Held bytes are all SP by construction;
no HT is held. A step returns its emissions in order and the complete
next state.

Let `n = expand_width tab_size`. Always advance the §80 component by
taking the state `e'` from `expand_byte False tab_size e b`, regardless
of `all` or `b`. Eligibility uses the incoming flag:
`bool_or all (expand_leading e)`. From the start, a nonblank other than LF
clears that flag, and LF restores it. A held single means `h = 1` and
`expand_on_stop e` is true. The current byte reaches a stop when
`expand_on_stop e'` is true: this is the flag the next byte reads as
its incoming stop test.

Every §80 component reachable from `unexpand_start` at fixed spacing
is coherent. On these states the §80 bridge identifies the cache test
with divisibility of `expand_column` by `n`, including at column zero
and when `tab_size` is `Zero` (effective width one). The byte rule reads
the cache, not the column or a divisibility witness. The dispatch costs
O(1) apart from the §80 step and emitting bytes; in particular neither
stop test walks the column.

Apply rule (a) as a prefix when it applies, then exactly one of (b)–(e):

1. **(a) Held single followed by an eligible blank.** Emit `unexpand_ht`
   for the held SP, set `h` to zero and `p` to true, then process the
   current byte by (b) or (c). This prefix does not advance `e` again.
2. **(b) Eligible SP.** If `expand_on_stop e'` and `p` are true, emit
   `unexpand_ht` and set `h` to zero. If `expand_on_stop e'` is true and
   `p` is false, hold the single SP (`h = 1`). Otherwise increment `h`.
   In the latter two cases this rule emits nothing. Set `p` to true in
   all three cases.
3. **(c) Eligible HT.** Emit the input byte `b`, not `unexpand_ht`.
   This absorbs all the currently held SPs, so set `h` to zero and `p`
   to true. After (a), there are no SPs left to absorb.
4. **(d) Ineligible blank.** Copy `b` and set `p` to true. `h` is already
   zero in a reachable state: the nonblank that ended eligibility flushed
   it. This rule leaves the held count unchanged.
5. **(e) Any other byte.** Emit `h` copies of `expand_sp`, then `b`.
   Set `h` to zero and `p` to `is_newline b` from §77. The column effect
   comes entirely from §80: BS steps back with a clamp at zero, CR
   advances one, and LF resets. Returning to column zero by BS does not
   set `p`. Neither BS nor CR deletes emitted bytes or reopens the leading
   prefix.

At a line start the first SP reaches column one. At effective width one
it reaches a stop, so the initial `p = True` makes rule (b) emit HT. At
larger widths that SP does not reach a stop and sets `p` to true before
the first stop is reached. This is why the initial value affects emitted
bytes only at effective width one.

From `unexpand_start`, a pending run contains only SPs since the most
recent stop, except for a held single that has just reached a stop. Rule
(a) resolves that exception before the next eligible blank, and any
nonblank flushes it. Thus the reachable count is at most `n` (in fact at
most `n − 1` for `n ≥ 2`). At width one an eligible SP after a non-LF
nonblank can still be held, for example after `a` in all-blank mode.
This bound concerns held byte count, not the magnitude of the true column.

## 2. Chunks, finish, and client boundary

```ken
pub fn unexpand_step (all : Bool) (tab_size : Nat) (s : UnexpandState) (xs : List UInt8) : UnexpandStep =
  match xs {
    Nil ↦ MkUnexpandStep (Nil UInt8) s;
    Cons b rest ↦ match unexpand_byte all tab_size s b {
      MkUnexpandStep e1 s1 ↦ match unexpand_step all tab_size s1 rest {
        MkUnexpandStep e2 s2 ↦ MkUnexpandStep (list_append UInt8 e1 e2) s2
      }
    }
  }

pub fn unexpand_finish (s : UnexpandState) : List UInt8
pub fn unexpand_list (all : Bool) (tab_size : Nat) (xs : List UInt8) : List UInt8
pub fn unexpand_bytes (all : Bool) (tab_size : Nat) (b : Bytes) : Bytes
```

`unexpand_finish (MkUnexpandState e h p)` returns `h` copies of
`expand_sp`. Like a following nonblank, EOF leaves a held single as SP;
it contributes no further input byte. `unexpand_list` steps from
`unexpand_start` and appends `unexpand_finish` of the returned state to
that step's emissions. `unexpand_bytes` is
`list_to_bytes (unexpand_list all tab_size (bytes_to_list b))`, using the
structural views of [§37.2.6](../30-surface/37-strings-collections.md).

A client using `readRange` passes the entire returned state unchanged to
the next chunk, keeps mode and spacing fixed, and emits the returned
segments in order. An empty chunk leaves the state unchanged. The client
finishes once at EOF, not at a chunk boundary.

The default mode is leading blanks only (`all = False`) at width eight.
`-a` selects `all = True`; a single positive `-t N` also selects that mode.
The client rejects tab lists, `--first-only`, and `-t 0`. The pure operation
still treats zero spacing as one, as §80 does. The package does not parse
options or perform I/O, and its `Nat` column does not wrap.

## 3. Completion laws

All eight laws below require checked bodies without adding to the exact
trusted identity set. In particular, the classifier hypotheses of L1 are
client premises, not package facts or new trusted declarations.

The following helpers are private. The predicates mirror the byte
dispatch. `held_single` reads the incoming §80 state's cache; its test
is the same for every `tab_size`. `l5_emissions` observes the two-byte
step without finishing it. `l6_emissions` describes its named HT bytes
without testing those constants.

```ken
fn is_one (h : Nat) : Bool =
  match h {
    Zero ↦ False;
    Suc k ↦ match k {
      Zero ↦ True;
      Suc rest ↦ False
    }
  }

fn held_single (tab_size : Nat) (e : ExpandState) (h : Nat) : Bool =
  bool_and (is_one h) (expand_on_stop e)

fn input_sp (b : UInt8) : Bool = uint8_deceq_eq b expand_sp

fn input_blank (b : UInt8) : Bool = bool_or (input_sp b) (is_tab b)

fn next_expand (step : ExpandStep) : ExpandState =
  match step {
    MkExpandStep emitted s ↦ s
  }

fn unexpand_emissions (step : UnexpandStep) : List UInt8 =
  match step {
    MkUnexpandStep emitted s ↦ emitted
  }

fn unexpand_column_state (step : UnexpandStep) : ExpandState =
  match step {
    MkUnexpandStep emitted (MkUnexpandState e h p) ↦ e
  }

fn unexpand_held (step : UnexpandStep) : Nat =
  match step {
    MkUnexpandStep emitted (MkUnexpandState e h p) ↦ h
  }

fn unexpand_join_steps (all : Bool) (tab_size : Nat) (s : UnexpandState)
      (a : List UInt8) (b : List UInt8) : UnexpandStep =
  match unexpand_step all tab_size s a {
    MkUnexpandStep e1 s1 ↦ match unexpand_step all tab_size s1 b {
      MkUnexpandStep e2 s2 ↦ MkUnexpandStep (list_append UInt8 e1 e2) s2
    }
  }

fn l5_emissions (all : Bool) (tab_size : Nat) (e : ExpandState)
      (sp : UInt8) (b : UInt8) : List UInt8 =
  unexpand_emissions (unexpand_step all tab_size (MkUnexpandState e Zero False)
    (Cons UInt8 sp (Cons UInt8 b (Nil UInt8))))

fn starts_with_unexpand_ht (xs : List UInt8) : Omega =
  match xs {
    Nil ↦ Bottom;
    Cons b rest ↦ Equal UInt8 b unexpand_ht
  }

fn l6_emissions (single : Bool) : List UInt8 =
  match single {
    True ↦ Cons UInt8 unexpand_ht (Cons UInt8 unexpand_ht (Nil UInt8));
    False ↦ Cons UInt8 unexpand_ht (Nil UInt8)
  }
```

```ken
pub theorem unexpand_round_trip (all : Bool) (tab_size : Nat) (xs : List UInt8)
      (ht_tab : IsTrue (is_tab unexpand_ht))
      (ht_not_newline : IsTrue (bool_not (is_newline unexpand_ht)))
      (ht_not_backspace : IsTrue (bool_not (is_backspace unexpand_ht)))
      (sp_not_newline : IsTrue (bool_not (is_newline expand_sp)))
      (sp_not_backspace : IsTrue (bool_not (is_backspace expand_sp)))
      (sp_not_tab : IsTrue (bool_not (is_tab expand_sp)))
      (sp_blank : IsTrue (is_blank expand_sp))
    : Equal (List UInt8)
        (expand_list False tab_size (unexpand_list all tab_size xs))
        (expand_list False tab_size xs)

pub theorem unexpand_column_agreement (all : Bool) (tab_size : Nat)
      (e : ExpandState) (h : Nat) (p : Bool) (xs : List UInt8)
    : Equal ExpandState
        (unexpand_column_state (unexpand_step all tab_size (MkUnexpandState e h p) xs))
        (next_expand (expand_step False tab_size e xs))

pub theorem unexpand_chunked (all : Bool) (tab_size : Nat) (s : UnexpandState)
      (a : List UInt8) (b : List UInt8)
    : Equal UnexpandStep (unexpand_step all tab_size s (list_append UInt8 a b))
        (unexpand_join_steps all tab_size s a b)

pub theorem unexpand_bounded (all : Bool) (tab_size : Nat) (xs : List UInt8)
    : IsTrue (leq_nat
        (unexpand_held (unexpand_step all tab_size unexpand_start xs))
        (expand_width tab_size))

pub theorem unexpand_single_blank (all : Bool) (tab_size : Nat) (e : ExpandState)
      (b : UInt8) (following : UInt8)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (eligible : IsTrue (bool_or all (expand_leading e)))
      (stop : IsTrue (expand_on_stop (next_expand (expand_byte False tab_size e b))))
    : And
        ((nonblank : IsTrue (bool_not (input_blank following))) →
          Equal (List UInt8) (l5_emissions all tab_size e b following)
            (Cons UInt8 expand_sp (Cons UInt8 following (Nil UInt8))))
        ((blank : IsTrue (input_blank following)) →
          (kept : Equal Bool
            (expand_leading (next_expand (expand_byte False tab_size e b)))
            (expand_leading e)) →
          starts_with_unexpand_ht (l5_emissions all tab_size e b following))

pub theorem unexpand_converts (all : Bool) (tab_size : Nat) (e : ExpandState)
      (h : Nat) (b : UInt8)
      (sp_input : IsTrue (input_sp b))
      (eligible : IsTrue (bool_or all (expand_leading e)))
      (stop : IsTrue (expand_on_stop (next_expand (expand_byte False tab_size e b))))
    : And
        (Equal (List UInt8)
          (unexpand_emissions (unexpand_byte all tab_size (MkUnexpandState e h True) b))
          (l6_emissions (held_single tab_size e h)))
        (Equal Nat
          (unexpand_held (unexpand_byte all tab_size (MkUnexpandState e h True) b))
          Zero)

pub theorem unexpand_tab_absorbs (all : Bool) (tab_size : Nat) (e : ExpandState)
      (h : Nat) (p : Bool) (b : UInt8)
      (not_sp : IsTrue (bool_not (input_sp b)))
      (tab : IsTrue (is_tab b))
      (eligible : IsTrue (bool_or all (expand_leading e)))
      (not_single : IsTrue (bool_not (held_single tab_size e h)))
    : And
        (Equal (List UInt8)
          (unexpand_emissions (unexpand_byte all tab_size (MkUnexpandState e h p) b))
          (Cons UInt8 b (Nil UInt8)))
        (Equal Nat
          (unexpand_held (unexpand_byte all tab_size (MkUnexpandState e h p) b))
          Zero)

pub theorem unexpand_leading_scope (tab_size : Nat) (e : ExpandState)
      (h : Nat) (p : Bool) (b : UInt8)
      (not_leading : Equal Bool (expand_leading e) False)
      (blank : IsTrue (input_blank b))
    : Equal (List UInt8)
        (unexpand_emissions (unexpand_byte False tab_size (MkUnexpandState e h p) b))
        (Cons UInt8 b (Nil UInt8))
```

- **L1 — round trip.** A client can compare expanded forms without losing
  ordinary bytes. There is no restriction on the input, including BS. The
  seven closed classifier facts are true of the specified byte values;
  they are hypotheses only because the kernel cannot evaluate the required
  classifier tests on byte literals. The three HT premises are the tests
  for §80's eligible HT branch, and the three `sp_not_*` premises select
  its ordinary-byte branch for a flushed SP. `sp_blank` preserves the
  incoming leading flag across that SP, as expanding an HT does.
- **L2 — column agreement.** A client can use the full §80 state, not a
  second column model or the output's state before finishing pending SPs.
- **L3 — chunking.** A client can regroup adjacent chunks without changing
  the emissions or the final state. Appending `unexpand_finish` once to
  the emissions from `unexpand_start` yields `unexpand_list`, as in §2.
- **L4 — bound.** A client may bound the held count by the effective width
  on any prefix from `unexpand_start`. Only SPs may be held, by construction.
- **L5 — single blank.** When `h = 0` and `p` is false, as after a non-LF
  nonblank, an eligible SP reaching a stop stays an SP before a nonblank.
  Before a blank, the two-byte step begins with `unexpand_ht` when `kept`
  equates the leading flags of the returned and incoming §80 states. It
  names the carried eligibility, not the whole returned step or a column
  equation. EOF
  preserves the SP via `unexpand_finish`; LF takes the nonblank arm.
- **L6 — conversion.** When `p` is true and an eligible SP reaches a stop,
  exactly one `unexpand_ht` is emitted for the current run. In an incoming
  held-single state the step emits two `unexpand_ht` bytes, the first for
  the held single. Both cases leave `h = 0`.
- **L7 — HT absorbs.** A client sees exactly the input HT `b` and no held
  SPs after an eligible HT outside the held-single case.
- **L8 — leading scope.** Without all-blank conversion, a client sees
  blanks after the first nonblank copied. L2 supplies the reset at LF.

L2 and L3 are structural equalities for any carried state. L5–L8
state the dispatch on the cache for any state without a coherence
premise; L8 describes a false leading flag through its accessor.
L1 and L4 start at `unexpand_start`. Their proofs lift
`expand_preserves_coherence` to `expand_step` by induction on the input
list, use `expand_start_coherent`, and transfer the resulting fact to
the carried §80 component via L2. `expand_on_stop_divides` and
`expand_divides_on_stop` then justify the column-based stop and bound
arguments without exposing the countdown definition. The start and
post-LF states have a coherent column zero and `h = 0`, so the held-run
condition is vacuous even though `p = True`. If the next byte is SP
at width one, its replacement HT advances the same single column; at
larger widths the SP is held. This adds no classifier premise to L1 or
new held-count case to L4.

For the round-trip induction, compare the expansion of emitted bytes
followed by the held SPs with the expansion of the consumed input. A run
that converts reaches the next stop from its starting column; an input
HT that absorbs SPs reaches the same stop as an HT from before those
SPs. A held single followed by a blank splits at its stop, so each
replacement HT reaches the corresponding stop. A nonblank first flushes
SPs verbatim, so the two expansions see that byte at the same column,
including at the BS clamp and at LF. The final finish supplies the held
SPs in the prefix comparison. L2 provides the input-side state used in
this argument. L2–L8 do not require facts about the value of an emitted
literal: they use input classifications, structural equalities and
bounds, or equalities to the named bytes.

The following private composition lemma supplies L5's `kept`. Eliminate
`e` in the proof to obtain its three fields. Transport the closed SP
classifier hypotheses from L1 to `b` using `uint8_deceq_sound`.
With `initial = False`, the negative tab test implies no conversion;
the negative LF and BS tests select §80's `expand_other`. Use `cong`
through the composition of `next_expand` and `expand_leading` to read
that law's returned flag. With incoming `False` the flag stays `False`;
with incoming `True` the transported `sp_blank` makes it `True`. The
lemma needs neither coherence nor a type spelling the returned cache.
Its classifier premises come from L1, not from L5.

```ken
theorem first_space_preserves (tab_size : Nat) (e : ExpandState) (b : UInt8)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (sp_not_newline : IsTrue (bool_not (is_newline expand_sp)))
      (sp_not_backspace : IsTrue (bool_not (is_backspace expand_sp)))
      (sp_not_tab : IsTrue (bool_not (is_tab expand_sp)))
      (sp_blank : IsTrue (is_blank expand_sp))
    : Equal Bool
        (expand_leading (next_expand (expand_byte False tab_size e b)))
        (expand_leading e)
```

## 4. Worked observations and refused twins

The rows below are byte observations from GNU coreutils 9.7 under
`LC_ALL=C` and follow from §1. `.` denotes SP, `T` HT, `B` BS, `R` CR,
and `/` LF. Width is eight in the two client modes without `-t`. The
pure first-only row sets `all = False`; it does not add a client option.

| Options | Input | Output | Derivation |
|---|---|---|---|
| default | `....a.......b/` | `....a.......b/` | Flush four at `a`, then copy ineligible blanks. |
| default | `........x/` | `Tx/` | Eighth SP has a blank predecessor and reaches stop 8. |
| default | `.........x/` | `T.x/` | Convert at 8; hold one more, then flush at `x`. |
| default | `.......` | `.......` | No stop reached; finish flushes all seven. |
| `-t 4` | `abc.d` | `abc.d` | SP reaches 4 alone; `d` flushes it. |
| `-t 4` | `abc..x` | `abcT.x` | First SP is held at 4; next SP converts it, then is held at 5. |
| `-t 4` | `abc.Tx` | `abcTTx` | Held single converts to the first HT; the input HT reaches 8. |
| `-t 1` | `a.b` | `a.b` | SP reaches 2 after a nonblank; `b` flushes it. |
| `-t 1` | `.x` | `Tx` | The first SP reaches a stop with the line-start flag set. |
| Pure, width one, `all = False` | `.x` | `Tx` | The first SP is eligible in leading-only mode too. |
| `-t 1` | `/.` | `/T` | LF resets the flag, so the last SP converts before EOF. |
| `-t 1` | `aB.x` | `aB.x` | BS returns to column zero without setting the flag. |
| `-t 1` | `..x` | `TTx` | Each SP converts on its own; `p` is true from the start. |
| `-t 1` | `a..x` | `aTTx` | The SP after `a` is held; the second SP emits both HTs. |
| default | `..Tx/` | `Tx/` | The HT absorbs two SPs and goes to 8. |
| `-t 4` | `.......Tx/` | `TTx/` | Convert at 4; the HT absorbs the next three SPs and goes to 8. |
| `-a` | `aRb......c` | `aRbT.c` | CR advances 1 to 2; `b` reaches 3; five SPs reach 8, one remains. |
| `-a` | `....a.......b/` | `....aT....b/` | Flush four before `a`; three SPs reach 8, four remain. |
| `-t 4` | `abB...x` | `abBTx` | BS takes 2 to 1; three SPs reach 4 and convert. |
| `-t 4` | `abcdB.....x` | `abcdBTTx` | BS takes 4 to 3; the first SP is held at 4. The next SP emits its HT; the last SP reaches 8 and emits the second HT. |
| `-t 4` | `abc.` | `abc.` | EOF flushes the single held at 4. |
| `-t 4` | `abc./` | `abc./` | LF flushes the single at 4, copies LF, and resets. |

These named refused twins identify the violated observation rather than a
parse or checker error. They are not claims of conformance execution.

| Law | Refused twin | Distinguishing observation |
|---|---|---|
| L1 | `drop_nonblank` | In the width-eight `........x/` row, dropping `x` keeps `T/` but its expansion loses `x`. |
| L2 | `reset_cr_column` | After `aR`, a CR-reset variant returns column 0 instead of §80's column 2. |
| L3 | `drop_held_at_split` | At `-t 4`, split `abc.` / `d`. Clearing only the held count drops the SP, yielding `abcd` instead of `abc.d`. |
| L4 | `hold_through_stops` | At width one, holding both SPs of `..` leaves 2 pending instead of a count at most 1. |
| L5 | `convert_single_before_nonblank` | `abc.d` becomes `abcTd` instead of staying unchanged. |
| L5 | `never_convert_held_single` | `abc..x` becomes `abc..x` rather than `abcT.x`; the step over the two blanks lacks the initial HT. |
| L6 | `identity` | In `........x/`, the eighth SP is copied instead of emitting the required HT. L1 alone would accept identity. |
| L6 | `omit_held_single_ht` | At width one in all mode on `a..x`, the second SP's step emits only `[HT]` instead of `[HT, HT]`. |
| L6 | `flush_held_single_as_sp` | The same step emits `[SP, HT]` instead of `[HT, HT]`. |
| Line start | `clear_line_start` | At width one, a false start flag gives `.x` instead of `Tx`; a false post-LF flag gives `/.` instead of `/T`. |
| Line start | `set_at_column_zero` | At width one in all mode, setting the flag when BS returns to zero gives `aBTx` instead of `aB.x`. |
| L7 | `ht_does_not_absorb` | `..Tx/` keeps both SPs before the input HT. Its expansion still agrees, but the eligible HT step must emit only `[b]`. |
| L8 | `always_all` | Without options, `....a.......b/` becomes `....aT....b/` instead of staying unchanged. |

## 5. Reuse and trust

Reuse §80's `ExpandState`, `expand_start`, `expand_sp`, classifiers and
expand operations. Read leading eligibility with `expand_leading` and
stops with `expand_on_stop`; reuse `expand_width` for the bound and the
§80 coherence laws for the proofs. `next_expand` is a local projection
of the exported `MkExpandStep`, not an import of §80's private helper. Use
[§77](77-text-lines.md) `is_newline` and [§79](79-byte-folding.md) `is_blank`
for the L1 premises. Use `list_append` from `Data.Collections.Derived`,
`And` from `Core.Logic.Conjunction`, and `IsTrue`, `leq_nat`, `bool_and`,
`bool_not`, and `bool_or` from `Core.Classes.LawfulClasses`. Neither
package requires a change to the kernel, primitives, host, or
`trusted_base()`.
