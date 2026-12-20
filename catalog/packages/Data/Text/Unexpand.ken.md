# Converting blanks to tabs at fixed stops

`Data.Text.Unexpand` replaces runs of SP bytes that reach a tab stop with HT
bytes, the reverse of `Data.Text.Expand`. By default it converts only the
blanks at the start of a line, as `unexpand` does; with `all` set it converts
every run, as `unexpand -a` does. A run that has not yet reached a stop is
held back, so the step carries held spaces from one chunk to the next and the
client finishes once at the end of input. The laws prove that expanding the
result gives the expansion of the input, and that any chunking gives the
result of the whole input.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The coreutils `unexpand` tool in the C locale (`LC_ALL=C unexpand [-a] [-t
N]`) counts columns as `expand` does: one per byte, HT to the next multiple of
`N`, BS back one, LF to column zero. This package takes that column model from
`Data.Text.Expand` instead of keeping a second one. It is the pure byte
operation; the client parses options, reads chunks and writes the result.

Unlike expansion, the operation cannot decide what to emit for an SP when it
reads it. The SP becomes part of an HT only if its run reaches a stop before a
nonblank arrives, so the step holds a count of pending SPs. The count is
carried across chunk boundaries and flushed by the next nonblank or by
`unexpand_finish` at the end of input.

`unexpand_round_trip` proves that expanding the output gives the expansion of
the input, for every input and both modes. `unexpand_column_agreement` says
the state's column is the one `Data.Text.Expand` computes for the consumed
input. `unexpand_chunked` proves that two steps give the result of one step
over the concatenation, and `unexpand_bounded` bounds the held count by the
spacing. `unexpand_single_blank`, `unexpand_converts`, `unexpand_tab_absorbs`
and `unexpand_leading_scope` give the emissions of the rules that decide
between SP and HT.

The contract is spec §81,
[Converting blanks to tabs at fixed stops](../../../../spec/50-stdlib/81-tab-unexpansion.md).

## Definition

### State and steps

`MkUnexpandState e h p` holds the `Data.Text.Expand` state `e` for the input
consumed, the number `h` of held SPs, and a flag `p` that is true when the
previous input byte was a blank or no byte of the current line has been
consumed. Only SPs are ever held, so a count records them. A step
`MkUnexpandStep emitted next` holds one call's emissions in order and the
complete state for the next call. `unexpand_start` is the start of a line
with nothing held and `p` true.

`unexpand_ht` is ASCII HT, `0x09`. The SP byte is `expand_sp` from
`Data.Text.Expand`; there is no second SP constant. A blank is SP or HT.

`unexpand_step` runs the byte rules over a chunk, joins their emissions in
order and returns the final state. `unexpand_finish` flushes the held SPs.
`unexpand_list` steps from `unexpand_start` and appends the finish once, and
`unexpand_bytes` is the same operation on `Bytes`.

```ken
import Algorithm.Numeric.Gcd (Divides, MkDivides)

import Core.Classes.LawfulClasses
  (IsTrue,
    and_true,
    bool_and,
    bool_not,
    bool_or,
    leq_nat,
    or_left,
    or_right,
    uint8_deceq_eq,
    uint8_deceq_sound)

import Core.Logic.And (Both)

import Core.Logic.Conjunction (And)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_all, list_append)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add, add_cancel_r, mul)

import Data.Numeric.Nat.Order (leq_nat_add_left_bound, lt_nat, sub)

import Data.Text.Expand
  (ExpandState,
    MkExpandState,
    ExpandStep,
    MkExpandStep,
    expand_start,
    expand_column,
    expand_leading,
    expand_on_stop,
    expand_width,
    coherent,
    expand_sp,
    is_tab,
    is_backspace,
    expand_byte,
    expand_step,
    expand_list,
    expand_newline,
    expand_backspace,
    expand_other,
    expand_stops,
    expand_chunked,
    expand_start_coherent,
    expand_preserves_coherence,
    expand_on_stop_divides,
    expand_divides_on_stop)

import Data.Text.Fold (is_blank)

import Data.Text.Lines (is_newline)

pub const unexpand_ht : UInt8 = (9 : UInt8)

pub data UnexpandState = MkUnexpandState ExpandState Nat Bool

export MkUnexpandState

pub const unexpand_start : UnexpandState = MkUnexpandState expand_start Zero True

pub data UnexpandStep = MkUnexpandStep (List UInt8) UnexpandState

export MkUnexpandStep

pub fn unexpand_step
      (all : Bool) (tab_size : Nat) (s : UnexpandState) (xs : List UInt8)
    : UnexpandStep =
  match xs {
    Nil ↦ MkUnexpandStep (Nil UInt8) s;
    Cons b rest ↦
      match unexpand_byte all tab_size s b {
        MkUnexpandStep e1 s1 ↦
          match unexpand_step all tab_size s1 rest {
            MkUnexpandStep e2 s2 ↦ MkUnexpandStep (list_append UInt8 e1 e2) s2
          }
      }
  }

pub fn unexpand_finish (s : UnexpandState) : List UInt8 =
  match s {
    MkUnexpandState e h p ↦ held_spaces h
  }

pub fn unexpand_list (all : Bool) (tab_size : Nat) (xs : List UInt8) : List UInt8 =
  match unexpand_step all tab_size unexpand_start xs {
    MkUnexpandStep emitted s ↦ list_append UInt8 emitted (unexpand_finish s)
  }

pub fn unexpand_bytes (all : Bool) (tab_size : Nat) (b : Bytes) : Bytes =
  list_to_bytes (unexpand_list all tab_size (bytes_to_list b))

pub fn unexpand_byte
      (all : Bool) (tab_size : Nat) (s : UnexpandState) (b : UInt8)
    : UnexpandStep =
  match s {
    MkUnexpandState e h p ↦
      unexpand_rule
        b
        (next_expand (expand_byte False tab_size e b))
        h
        p
        (input_sp b)
        (is_tab b)
        (bool_or all (expand_leading e))
        (held_single tab_size e h)
        (expand_on_stop (next_expand (expand_byte False tab_size e b)))
  }
```

### The byte rules

Every byte advances the expansion state through `expand_byte False
tab_size`, whatever the mode and the byte, so the column is always the
column of `Data.Text.Expand`. Both stop tests read the stop flag
`expand_on_stop` that the expansion state carries: the incoming state's flag
for a held single, and the returned state's flag for the byte's own column.
Neither test walks the column, so the dispatch costs constant work beside
the expansion step. `expand_width` is the effective width, which treats a
zero `tab_size` as one.

`unexpand_byte` computes each test once and passes the results to
`unexpand_rule`: whether the byte is SP (`input_sp`), whether it is HT
(`is_tab`), whether conversion is eligible (`all`, or the incoming leading
flag), whether the state holds a single SP that sits on a stop
(`held_single`), and whether the byte reaches a stop. The SP test
comes first, and only a byte that is not SP is tested for HT.

- **An eligible SP.** After a held single, `with_ht` first emits an HT for
  it and the run restarts empty. Then `space_rule` decides: at a stop after
  a blank it emits HT for the run and clears the count; at a stop after a
  nonblank it holds the single SP, which stays SP if a nonblank follows; and
  short of a stop it holds one more.
- **An eligible HT.** `absorb` emits the input HT and drops the held SPs,
  since the HT reaches the same stop from before them. After a held single,
  the HT for it comes first.
- **An ineligible blank.** `copy_blank` copies it and leaves the count.
- **Any other byte.** The held SPs are flushed as SPs, then the byte is
  copied. The count returns to zero, and `p` is true exactly when the byte
  is LF, which starts a new line. BS back to column zero does not set it.

`held_spaces h` is `h` copies of `expand_sp`.

```ken
fn unexpand_rule
      (b : UInt8)
      (next : ExpandState)
      (h : Nat)
      (p : Bool)
      (sp : Bool)
      (tab : Bool)
      (eligible : Bool)
      (single : Bool)
      (stop : Bool)
    : UnexpandStep =
  match sp {
    True ↦
      match eligible {
        True ↦
          match single {
            True ↦ with_ht (space_rule next Zero True stop);
            False ↦ space_rule next h p stop
          };
        False ↦ copy_blank b next h
      };
    False ↦
      match tab {
        True ↦
          match eligible {
            True ↦
              match single {
                True ↦ with_ht (absorb b next);
                False ↦ absorb b next
              };
            False ↦ copy_blank b next h
          };
        False ↦
          MkUnexpandStep
            (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))
            (MkUnexpandState next Zero (is_newline b))
      }
  }

fn space_rule (next : ExpandState) (h : Nat) (p : Bool) (stop : Bool) : UnexpandStep =
  match stop {
    True ↦
      match p {
        True ↦
          MkUnexpandStep (Cons UInt8 unexpand_ht (Nil UInt8)) (MkUnexpandState next Zero True);
        False ↦ MkUnexpandStep (Nil UInt8) (MkUnexpandState next (Suc Zero) True)
      };
    False ↦ MkUnexpandStep (Nil UInt8) (MkUnexpandState next (Suc h) True)
  }

fn absorb (b : UInt8) (next : ExpandState) : UnexpandStep =
  MkUnexpandStep (Cons UInt8 b (Nil UInt8)) (MkUnexpandState next Zero True)

fn copy_blank (b : UInt8) (next : ExpandState) (h : Nat) : UnexpandStep =
  MkUnexpandStep (Cons UInt8 b (Nil UInt8)) (MkUnexpandState next h True)

fn with_ht (step : UnexpandStep) : UnexpandStep =
  match step {
    MkUnexpandStep emitted s ↦ MkUnexpandStep (Cons UInt8 unexpand_ht emitted) s
  }

fn next_expand (step : ExpandStep) : ExpandState =
  match step {
    MkExpandStep emitted s ↦ s
  }

fn input_blank (b : UInt8) : Bool = bool_or (input_sp b) (is_tab b)

fn input_sp (b : UInt8) : Bool = uint8_deceq_eq b expand_sp

fn held_single (tab_size : Nat) (e : ExpandState) (h : Nat) : Bool =
  bool_and (is_one h) (expand_on_stop e)

fn is_one (h : Nat) : Bool =
  match h {
    Zero ↦ False;
    Suc k ↦
      match k {
        Zero ↦ True;
        Suc rest ↦ False
      }
  }

fn held_spaces (h : Nat) : List UInt8 =
  match h {
    Zero ↦ Nil UInt8;
    Suc k ↦ Cons UInt8 expand_sp (held_spaces k)
  }
```

## Using it

A client keeps `all` and `tab_size` fixed, writes each step's emissions, and
passes the returned state unchanged to the next chunk. It finishes once, at
the end of input, never at a chunk boundary: a run of SPs split across chunks
may still reach a stop. The example reads that from `unexpand_chunked`: two
chunks stepped in turn and then finished give `unexpand_list` of the whole
input.

```ken example
fn unexpand_example_finished (step : UnexpandStep) : List UInt8 =
  match step {
    MkUnexpandStep emitted s ↦ list_append UInt8 emitted (unexpand_finish s)
  }

fn unexpand_example_chunks
      (all : Bool) (tab_size : Nat) (s : UnexpandState) (a : List UInt8) (b : List UInt8)
    : UnexpandStep =
  match unexpand_step all tab_size s a {
    MkUnexpandStep e1 s1 ↦
      match unexpand_step all tab_size s1 b {
        MkUnexpandStep e2 s2 ↦ MkUnexpandStep (list_append UInt8 e1 e2) s2
      }
  }

theorem unexpand_example_finish_once
      (all : Bool) (tab_size : Nat) (a : List UInt8) (b : List UInt8)
    : Equal
        (List UInt8)
        (unexpand_list all tab_size (list_append UInt8 a b))
        (unexpand_example_finished (unexpand_example_chunks all tab_size unexpand_start a b)) =
  cong
    UnexpandStep
    (List UInt8)
    (unexpand_step all tab_size unexpand_start (list_append UInt8 a b))
    (unexpand_example_chunks all tab_size unexpand_start a b)
    unexpand_example_finished
    (unexpand_chunked all tab_size unexpand_start a b)
```

## Laws & proofs

### Helpers in the law statements

`unexpand_emissions`, `unexpand_column_state` and `unexpand_held` read a
step's emissions, its expansion state and its held count.
`unexpand_join_steps` feeds two chunks in order and joins their emissions.
`l5_emissions` observes the two-byte step from a state with nothing held,
without finishing it. `starts_with_unexpand_ht` asks for a list whose first
byte is `unexpand_ht`, and `l6_emissions` names the HT bytes of a conversion
without testing those constants.

```ken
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

fn unexpand_join_steps
      (all : Bool) (tab_size : Nat) (s : UnexpandState) (a : List UInt8) (b : List UInt8)
    : UnexpandStep =
  match unexpand_step all tab_size s a {
    MkUnexpandStep e1 s1 ↦
      match unexpand_step all tab_size s1 b {
        MkUnexpandStep e2 s2 ↦ MkUnexpandStep (list_append UInt8 e1 e2) s2
      }
  }

fn l5_emissions
      (all : Bool) (tab_size : Nat) (e : ExpandState) (sp : UInt8) (b : UInt8)
    : List UInt8 =
  unexpand_emissions
    (unexpand_step
      all
      tab_size
      (MkUnexpandState e Zero False)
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

### The eight laws

**Round trip.** Expanding the output gives the expansion of the input, for
every input, including BS, and both modes. The seven premises are true of the
actual bytes: HT is a tab and neither LF nor BS, and SP is none of LF, BS and
HT but is blank. They are hypotheses because the kernel cannot evaluate those
byte tests on literals. A client discharges them once.

```ken
pub theorem unexpand_round_trip
      (all : Bool)
      (tab_size : Nat)
      (xs : List UInt8)
      (ht_tab : IsTrue (is_tab unexpand_ht))
      (ht_not_newline : IsTrue (bool_not (is_newline unexpand_ht)))
      (ht_not_backspace : IsTrue (bool_not (is_backspace unexpand_ht)))
      (sp_not_newline : IsTrue (bool_not (is_newline expand_sp)))
      (sp_not_backspace : IsTrue (bool_not (is_backspace expand_sp)))
      (sp_not_tab : IsTrue (bool_not (is_tab expand_sp)))
      (sp_blank : IsTrue (is_blank expand_sp))
    : Equal
        (List UInt8)
        (expand_list False tab_size (unexpand_list all tab_size xs))
        (expand_list False tab_size xs) =
  cong
    ExpandStep
    (List UInt8)
    (expand_step False tab_size expand_start (unexpand_list all tab_size xs))
    (expand_step False tab_size expand_start xs)
    expand_emissions
    (round_list
      (MkClassifiers
        ht_tab
        ht_not_newline
        ht_not_backspace
        sp_not_newline
        sp_not_backspace
        sp_not_tab
        sp_blank)
      all
      tab_size
      xs
      Zero
      True
      Zero
      True
      Proved)
```

**Column agreement.** After any chunk, the state's column is the expansion
state of `Data.Text.Expand` for the same input, so a client never needs a
second column model.

```ken
pub theorem unexpand_column_agreement
      (all : Bool) (tab_size : Nat) (e : ExpandState) (h : Nat) (p : Bool) (xs : List UInt8)
    : Equal ExpandState
        (unexpand_column_state (unexpand_step all tab_size (MkUnexpandState e h p) xs))
        (next_expand (expand_step False tab_size e xs)) =
  column_agree all tab_size xs (MkUnexpandState e h p)
```

**Chunking.** Two steps give the emissions and the final state of one step
over the concatenation.

```ken
pub theorem unexpand_chunked
      (all : Bool) (tab_size : Nat) (s : UnexpandState) (a : List UInt8) (b : List UInt8)
    : Equal UnexpandStep
        (unexpand_step all tab_size s (list_append UInt8 a b))
        (unexpand_join_steps all tab_size s a b) =
  let
    whole = unexpand_step all tab_size s (list_append UInt8 a b);
    first = unexpand_step all tab_size s a;
    joined = unexpand_from all tab_size b first;
    second = unexpand_step all tab_size (unexpand_state first) b
  in
    trans
      UnexpandStep
      whole
      (MkUnexpandStep
        (list_append UInt8 (unexpand_emissions first) (unexpand_emissions second))
        (unexpand_state second))
      joined
      (trans
        UnexpandStep
        whole
        (MkUnexpandStep (unexpand_emissions whole) (unexpand_state whole))
        (MkUnexpandStep
          (list_append UInt8 (unexpand_emissions first) (unexpand_emissions second))
          (unexpand_state second))
        (ustep_parts whole)
        (ustep_from_parts
          (unexpand_emissions whole)
          (list_append UInt8 (unexpand_emissions first) (unexpand_emissions second))
          (unexpand_state whole)
          (unexpand_state second)
          (uchunk_emissions all tab_size b a s)
          (uchunk_state all tab_size b a s)))
      (sym
        UnexpandStep
        joined
        (MkUnexpandStep
          (list_append UInt8 (unexpand_emissions first) (unexpand_emissions second))
          (unexpand_state second))
        (trans
          UnexpandStep
          joined
          (MkUnexpandStep (unexpand_emissions joined) (unexpand_state joined))
          (MkUnexpandStep
            (list_append UInt8 (unexpand_emissions first) (unexpand_emissions second))
            (unexpand_state second))
          (ustep_parts joined)
          (ustep_from_parts
            (unexpand_emissions joined)
            (list_append UInt8 (unexpand_emissions first) (unexpand_emissions second))
            (unexpand_state joined)
            (unexpand_state second)
            (ujoin_emissions all tab_size b first)
            (ujoin_state all tab_size b first))))
```

**Bound.** From `unexpand_start`, the held count never exceeds the effective
width `expand_width tab_size`.

```ken
pub theorem unexpand_bounded
      (all : Bool) (tab_size : Nat) (xs : List UInt8)
    : IsTrue
        (leq_nat
          (unexpand_held (unexpand_step all tab_size unexpand_start xs))
          (expand_width tab_size)) =
  bounded_for
    all
    tab_size
    xs
    (classify_move
      (is_newline expand_sp)
      Proved
      (is_tab expand_sp)
      Proved
      (is_backspace expand_sp)
      Proved)
```

**A single blank.** From a state with nothing held after a nonblank other
than LF, an eligible SP that reaches a stop stays SP when a nonblank follows.
When a blank follows, and the step keeps the leading flag, the two-byte step
starts with HT. The stop is the flag of the returned `Data.Text.Expand`
state.

```ken
pub theorem unexpand_single_blank
      (all : Bool)
      (tab_size : Nat)
      (e : ExpandState)
      (b : UInt8)
      (following : UInt8)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (eligible : IsTrue (bool_or all (expand_leading e)))
      (stop : IsTrue (expand_on_stop (next_expand (expand_byte False tab_size e b))))
    : And
        ((nonblank : IsTrue (bool_not (input_blank following)))
          → Equal
          (List UInt8)
          (l5_emissions all tab_size e b following)
          (Cons UInt8 expand_sp (Cons UInt8 following (Nil UInt8))))
        ((blank : IsTrue (input_blank following))
          → (kept : Equal
            Bool
            (expand_leading (next_expand (expand_byte False tab_size e b)))
            (expand_leading e))
          → starts_with_unexpand_ht
          (l5_emissions all tab_size e b following)) =
  let reached =
    l5_first all tab_size e b following sp_input eligible stop
  in
    (single_blank_then_nonblank all tab_size e b following reached,
      single_blank_then_blank all tab_size e b following eligible stop reached)

theorem single_blank_then_nonblank
      (all : Bool)
      (tab_size : Nat)
      (e : ExpandState)
      (b : UInt8)
      (following : UInt8)
      (reached : Equal
        (List UInt8)
        (l5_emissions all tab_size e b following)
        (after_held all tab_size following (next_expand (expand_byte False tab_size e b))))
      (nonblank : IsTrue (bool_not (input_blank following)))
    : Equal
        (List UInt8)
        (l5_emissions all tab_size e b following)
        (Cons UInt8 expand_sp (Cons UInt8 following (Nil UInt8))) =
  trans
    (List UInt8)
    (l5_emissions all tab_size e b following)
    (after_held all tab_size following (next_expand (expand_byte False tab_size e b)))
    (Cons UInt8 expand_sp (Cons UInt8 following (Nil UInt8)))
    reached
    (held_single_flushes
      all
      tab_size
      following
      (next_expand (expand_byte False tab_size e b))
      nonblank)

theorem held_single_flushes
      (all : Bool)
      (tab_size : Nat)
      (following : UInt8)
      (next : ExpandState)
      (nonblank : IsTrue (bool_not (input_blank following)))
    : Equal
        (List UInt8)
        (after_held all tab_size following next)
        (Cons UInt8 expand_sp (Cons UInt8 following (Nil UInt8))) =
  cong
    (List UInt8)
    (List UInt8)
    (unexpand_emissions
      (unexpand_byte all tab_size (MkUnexpandState next (Suc Zero) True) following))
    (list_append UInt8 (held_spaces (Suc Zero)) (Cons UInt8 following (Nil UInt8)))
    (λx. list_append UInt8 (Nil UInt8) (list_append UInt8 x (Nil UInt8)))
    (second_flushes
      following
      (next_expand (expand_byte False tab_size next following))
      (Suc Zero)
      True
      (input_sp following)
      (is_tab following)
      (bool_or all (expand_leading next))
      (held_single tab_size next (Suc Zero))
      (expand_on_stop (next_expand (expand_byte False tab_size next following)))
      nonblank)

theorem single_blank_then_blank
      (all : Bool)
      (tab_size : Nat)
      (e : ExpandState)
      (b : UInt8)
      (following : UInt8)
      (eligible : IsTrue (bool_or all (expand_leading e)))
      (stop : IsTrue (expand_on_stop (next_expand (expand_byte False tab_size e b))))
      (reached : Equal
        (List UInt8)
        (l5_emissions all tab_size e b following)
        (after_held all tab_size following (next_expand (expand_byte False tab_size e b))))
      (blank : IsTrue (input_blank following))
      (kept : Equal
        Bool
        (expand_leading (next_expand (expand_byte False tab_size e b)))
        (expand_leading e))
    : starts_with_unexpand_ht (l5_emissions all tab_size e b following) =
  J
    (λx _. starts_with_unexpand_ht x)
    (second_converts
      following
      (next_expand
        (expand_byte False tab_size (next_expand (expand_byte False tab_size e b)) following))
      (input_sp following)
      (is_tab following)
      (bool_or all (expand_leading (next_expand (expand_byte False tab_size e b))))
      (held_single tab_size (next_expand (expand_byte False tab_size e b)) (Suc Zero))
      (expand_on_stop
        (next_expand
          (expand_byte
            False
            tab_size
            (next_expand (expand_byte False tab_size e b))
            following)))
      blank
      (J
        (λx _. IsTrue (bool_or all x))
        eligible
        (sym
          Bool
          (expand_leading (next_expand (expand_byte False tab_size e b)))
          (expand_leading e)
          kept))
      stop)
    (sym
      (List UInt8)
      (l5_emissions all tab_size e b following)
      (after_held all tab_size following (next_expand (expand_byte False tab_size e b)))
      reached)
```

**Conversion.** After a blank or at a line start, an eligible SP that reaches a
stop emits one HT for its run, or two when a held single precedes it, and leaves
nothing held.

```ken
pub theorem unexpand_converts
      (all : Bool)
      (tab_size : Nat)
      (e : ExpandState)
      (h : Nat)
      (b : UInt8)
      (sp_input : IsTrue (input_sp b))
      (eligible : IsTrue (bool_or all (expand_leading e)))
      (stop : IsTrue (expand_on_stop (next_expand (expand_byte False tab_size e b))))
    : And
        (Equal
          (List UInt8)
          (unexpand_emissions (unexpand_byte all tab_size (MkUnexpandState e h True) b))
          (l6_emissions (held_single tab_size e h)))
        (Equal
          Nat
          (unexpand_held (unexpand_byte all tab_size (MkUnexpandState e h True) b))
          Zero) =
  rule_converts
    b
    (next_expand (expand_byte False tab_size e b))
    h
    (input_sp b)
    (is_tab b)
    (bool_or all (expand_leading e))
    (held_single tab_size e h)
    (expand_on_stop (next_expand (expand_byte False tab_size e b)))
    sp_input
    eligible
    stop
```

**An HT absorbs.** An eligible HT outside the held-single case emits exactly
itself and leaves nothing held.

```ken
pub theorem unexpand_tab_absorbs
      (all : Bool)
      (tab_size : Nat)
      (e : ExpandState)
      (h : Nat)
      (p : Bool)
      (b : UInt8)
      (not_sp : IsTrue (bool_not (input_sp b)))
      (tab : IsTrue (is_tab b))
      (eligible : IsTrue (bool_or all (expand_leading e)))
      (not_single : IsTrue (bool_not (held_single tab_size e h)))
    : And
        (Equal
          (List UInt8)
          (unexpand_emissions (unexpand_byte all tab_size (MkUnexpandState e h p) b))
          (Cons UInt8 b (Nil UInt8)))
        (Equal
          Nat
          (unexpand_held (unexpand_byte all tab_size (MkUnexpandState e h p) b))
          Zero) =
  rule_absorbs
    b
    (next_expand (expand_byte False tab_size e b))
    h
    p
    (input_sp b)
    (is_tab b)
    (bool_or all (expand_leading e))
    (held_single tab_size e h)
    (expand_on_stop (next_expand (expand_byte False tab_size e b)))
    not_sp
    tab
    eligible
    not_single
```

**Leading scope.** Without `all`, once the leading flag is false a blank is
copied as it is.

```ken
pub theorem unexpand_leading_scope
      (tab_size : Nat)
      (e : ExpandState)
      (h : Nat)
      (p : Bool)
      (b : UInt8)
      (not_leading : Equal Bool (expand_leading e) False)
      (blank : IsTrue (input_blank b))
    : Equal
        (List UInt8)
        (unexpand_emissions (unexpand_byte False tab_size (MkUnexpandState e h p) b))
        (Cons UInt8 b (Nil UInt8)) =
  J
    (λx _.
      Equal
        (List UInt8)
        (unexpand_emissions
          (unexpand_rule
            b
            (next_expand (expand_byte False tab_size e b))
            h
            p
            (input_sp b)
            (is_tab b)
            x
            (held_single tab_size e h)
            (expand_on_stop (next_expand (expand_byte False tab_size e b)))))
        (Cons UInt8 b (Nil UInt8)))
    (rule_copies
      b
      (next_expand (expand_byte False tab_size e b))
      h
      p
      (input_sp b)
      (is_tab b)
      (held_single tab_size e h)
      (expand_on_stop (next_expand (expand_byte False tab_size e b)))
      blank)
    (sym Bool (bool_or False (expand_leading e)) False not_leading)
```

### Stops on coherent states

The byte rules read the stop flag that `Data.Text.Expand` carries. The proofs
of the round trip and the bound argue about columns instead, with the
proof-side `on_stop`, which counts the distance to the next stop from the
column alone. `stop_bridge` says the two agree on every coherent state, by
the two bridge laws of `Data.Text.Expand` and `distance_divides`, which puts
the column plus its distance on a multiple of the width. `steps_coherent`
lifts `expand_preserves_coherence` from a byte to a chunk.

A law of `Data.Text.Expand` may return a distance that this package cannot
spell. `other_fields` and `back_fields` read the emissions, the column and the
flag of such a step, and `state_ext` rebuilds a coherent state from its column
and flag: two coherent states with the same column carry the same distance.
`rep tab_size c l` is a coherent state at column `c` with flag `l`, whose
distance is that of `c` SPs from the start of a line.

```ken
fn column_after (tab_size : Nat) (e : ExpandState) (b : UInt8) : Nat =
  expand_column (next_expand (expand_byte False tab_size e b))

fn on_stop (tab_size : Nat) (c : Nat) : Bool =
  match c {
    Zero ↦ True;
    Suc c2 ↦ is_one (stop_distance (expand_width tab_size) c2)
  }

fn stop_distance (n : Nat) (c : Nat) : Nat =
  match c {
    Zero ↦ n;
    Suc c2 ↦ distance_after n (stop_distance n c2)
  }

fn distance_after (n : Nat) (g : Nat) : Nat =
  match g {
    Zero ↦ n;
    Suc g1 ↦
      match g1 {
        Zero ↦ n;
        Suc g2 ↦ g1
      }
  }

fn held_at (tab_size : Nat) (c : Nat) (h : Nat) : Bool =
  bool_and (is_one h) (on_stop tab_size c)

fn state_cache (e : ExpandState) : Nat =
  match e {
    MkExpandState c t l ↦ t
  }

fn rep (tab_size : Nat) (c : Nat) (l : Bool) : ExpandState =
  MkExpandState
    c
    (state_cache (next_expand (expand_step False tab_size expand_start (held_spaces c))))
    l

theorem steps_coherent
      (tab_size : Nat) (xs : List UInt8)
    : (e : ExpandState)
      → coherent tab_size e
      → coherent tab_size (next_expand (expand_step False tab_size e xs)) =
  match xs {
    Nil ↦ λe. λvalid. valid;
    Cons b rest ↦
      λe.
        λvalid.
          J
            (λx _. coherent tab_size x)
            (steps_coherent
              tab_size
              rest
              (next_expand (expand_byte False tab_size e b))
              (expand_preserves_coherence False tab_size e b valid))
            (sym
              ExpandState
              (next_expand (expand_from tab_size rest (expand_byte False tab_size e b)))
              (next_expand
                (expand_step
                  False
                  tab_size
                  (next_expand (expand_byte False tab_size e b))
                  rest))
              (expand_from_next tab_size rest (expand_byte False tab_size e b)))
  }

theorem same_cache
      (tab_size : Nat)
      (c : Nat)
      (t1 : Nat)
      (t2 : Nat)
      (l1 : Bool)
      (l2 : Bool)
      (v1 : coherent tab_size (MkExpandState c t1 l1))
      (v2 : coherent tab_size (MkExpandState c t2 l2))
    : Equal Nat t1 t2 =
  J (λx _. Equal Nat t1 x → Equal Nat t1 t2) (λh. h) v2 v1

theorem state_eq
      (c1 : Nat)
      (c2 : Nat)
      (t1 : Nat)
      (t2 : Nat)
      (l1 : Bool)
      (l2 : Bool)
      (ec : Equal Nat c1 c2)
      (et : Equal Nat t1 t2)
      (el : Equal Bool l1 l2)
    : Equal ExpandState (MkExpandState c1 t1 l1) (MkExpandState c2 t2 l2) =
  J
    (λc _. Equal ExpandState (MkExpandState c1 t1 l1) (MkExpandState c t2 l2))
    (J
      (λt _. Equal ExpandState (MkExpandState c1 t1 l1) (MkExpandState c1 t l2))
      (J (λl _. Equal ExpandState (MkExpandState c1 t1 l1) (MkExpandState c1 t1 l)) Refl el)
      et)
    ec

theorem state_ext
      (tab_size : Nat) (e1 : ExpandState) (e2 : ExpandState)
    : coherent tab_size e1
      → coherent tab_size e2
      → Equal Nat (expand_column e1) (expand_column e2)
      → Equal Bool (expand_leading e1) (expand_leading e2)
      → Equal ExpandState e1 e2 =
  match e1 {
    MkExpandState c1 t1 l1 ↦
      match e2 {
        MkExpandState c2 t2 l2 ↦
          λv1.
            λv2.
              λec.
                λel.
                  state_eq
                    c1
                    c2
                    t1
                    t2
                    l1
                    l2
                    ec
                    (same_cache
                      tab_size
                      c2
                      t1
                      t2
                      l1
                      l2
                      (J (λx _. coherent tab_size (MkExpandState x t1 l1)) v1 ec)
                      v2)
                    el
      }
  }

theorem step_ext
      (x : ExpandStep) (y : ExpandStep)
    : Equal (List UInt8) (expand_emissions x) (expand_emissions y)
      → Equal ExpandState (next_expand x) (next_expand y)
      → Equal ExpandStep x y =
  match x {
    MkExpandStep e1 s1 ↦
      match y {
        MkExpandStep e2 s2 ↦ λee. λen. expand_parts e1 e2 s1 s2 ee en
      }
  }

theorem other_fields
      (tab_size : Nat)
      (c : Nat)
      (t : Nat)
      (l : Bool)
      (b : UInt8)
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
      (not_tab : IsTrue (bool_not (is_tab b)))
    : (emitted : Equal
        (List UInt8)
        (expand_emissions (expand_byte False tab_size (MkExpandState c t l) b))
        (Cons UInt8 b (Nil UInt8)))
      × (moved : Equal
          Nat
          (expand_column (next_expand (expand_byte False tab_size (MkExpandState c t l) b)))
          (Suc c))
      × Equal Bool
        (expand_leading (next_expand (expand_byte False tab_size (MkExpandState c t l) b)))
        (bool_and l (is_blank b)) =
  let
    step = expand_byte False tab_size (MkExpandState c t l) b;
    given =
      expand_other
        False
        tab_size
        c
        t
        l
        b
        not_newline
        not_backspace
        (not_and_true (is_tab b) not_tab)
  in
    (J
      (λst
        _.Equal
        (List UInt8)
        (expand_emissions st)
        (Cons UInt8 b (Nil UInt8))
        → Equal
        (List UInt8)
        (expand_emissions step)
        (Cons UInt8 b (Nil UInt8)))
      (λh.h)
      given
      Refl,
      J
        (λst
          _.Equal
          Nat
          (expand_column (next_expand st))
          (Suc c)
          → Equal
          Nat
          (expand_column (next_expand step))
          (Suc c))
        (λh.h)
        given
        Refl,
      J
        (λst
          _.Equal
          Bool
          (expand_leading (next_expand st))
          (bool_and l (is_blank b))
          → Equal
          Bool
          (expand_leading (next_expand step))
          (bool_and l (is_blank b)))
        (λh.h)
        given
        Refl)

theorem back_fields
      (tab_size : Nat)
      (c : Nat)
      (t : Nat)
      (l : Bool)
      (b : UInt8)
      (backspace : IsTrue (is_backspace b))
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_tab : IsTrue (bool_not (is_tab b)))
    : (moved : Equal
        Nat
        (expand_column (next_expand (expand_byte False tab_size (MkExpandState c t l) b)))
        (sub c (Suc Zero)))
      × Equal Bool
        (expand_leading (next_expand (expand_byte False tab_size (MkExpandState c t l) b)))
        False =
  let
    step = expand_byte False tab_size (MkExpandState c t l) b;
    given = expand_backspace False tab_size c t l b backspace not_newline not_tab
  in
    (J
      (λst
        _.Equal
        Nat
        (expand_column (next_expand st))
        (sub c (Suc Zero))
        → Equal
        Nat
        (expand_column (next_expand step))
        (sub c (Suc Zero)))
      (λh.h)
      given
      Refl,
      J
        (λst
          _.Equal
          Bool
          (expand_leading (next_expand st))
          False
          → Equal
          Bool
          (expand_leading (next_expand step))
          False)
        (λh.h)
        given
        Proved)

fn divides_next
      (m : Nat) (c : Nat) (g : Nat)
    : IsTrue (lt_nat Zero g)
      → Divides (Suc m) (add c g)
      → Divides (Suc m) (add (Suc c) (distance_after (Suc m) g)) =
  match g {
    Zero ↦ λpos. λdiv. absurd pos;
    Suc g1 ↦
      match g1 {
        Zero ↦
          λpos.
            λdiv.
              match div {
                MkDivides q eq ↦
                  MkDivides
                    (Suc m)
                    (add (Suc c) (Suc m))
                    (Suc q)
                    (cong Nat Nat (Suc c) (mul (Suc m) q) (λx. add x (Suc m)) eq)
              };
        Suc h ↦
          λpos.
            λdiv.
              match div {
                MkDivides q eq ↦
                  MkDivides
                    (Suc m)
                    (add (Suc c) (Suc h))
                    q
                    (trans
                      Nat
                      (add (Suc c) (Suc h))
                      (add c (Suc (Suc h)))
                      (mul (Suc m) q)
                      (cong
                        Nat
                        Nat
                        (add (Suc c) h)
                        (Suc (add c h))
                        Suc
                        ((proof suc_l for add) c h))
                      eq)
              }
      }
  }

fn distance_divides (m : Nat) (c : Nat) : Divides (Suc m) (add c (stop_distance (Suc m) c)) =
  match c {
    Zero ↦ MkDivides (Suc m) (add Zero (Suc m)) (Suc Zero) Refl;
    Suc c2 ↦
      divides_next
        m
        c2
        (stop_distance (Suc m) c2)
        (stop_distance_positive m c2)
        (distance_divides m c2)
  }

fn stop_divides
      (m : Nat) (c : Nat)
    : IsTrue (on_stop (Suc m) c) → Divides (expand_width (Suc m)) c =
  match c {
    Zero ↦ λstop. MkDivides (Suc m) Zero Zero Proved;
    Suc c2 ↦
      λstop.
        J
          (λd _. Divides (Suc m) (add c2 d))
          (distance_divides m c2)
          (one_of_is_one (stop_distance (Suc m) c2) stop)
  }

fn stop_true
      (tab_size : Nat) (c : Nat)
    : IsTrue (on_stop tab_size c) → Divides (expand_width tab_size) c =
  match tab_size {
    Zero ↦ stop_divides Zero c;
    Suc m ↦ stop_divides m c
  }

theorem divides_on
      (m : Nat) (c : Nat)
    : Divides (expand_width (Suc m)) c → IsTrue (on_stop (Suc m) c) =
  match c {
    Zero ↦ λdiv. Proved;
    Suc c2 ↦
      λdiv.
        J (λx _. IsTrue (is_one x)) Proved (unique_distance m c2 (Suc Zero) Proved Proved div)
  }

theorem stop_of_divides
      (tab_size : Nat) (c : Nat)
    : Divides (expand_width tab_size) c → IsTrue (on_stop tab_size c) =
  match tab_size {
    Zero ↦ divides_on Zero c;
    Suc m ↦ divides_on m c
  }

theorem bool_iff
      (x : Bool) (y : Bool)
    : (IsTrue x → IsTrue y) → (IsTrue y → IsTrue x) → Equal Bool x y =
  match x {
    True ↦
      match y {
        True ↦ λto. λfrom. Proved;
        False ↦ λto. λfrom. absurd (to Proved)
      };
    False ↦
      match y {
        True ↦ λto. λfrom. absurd (from Proved);
        False ↦ λto. λfrom. Proved
      }
  }

theorem stop_bridge
      (tab_size : Nat) (e : ExpandState) (valid : coherent tab_size e)
    : Equal Bool (expand_on_stop e) (on_stop tab_size (expand_column e)) =
  bool_iff
    (expand_on_stop e)
    (on_stop tab_size (expand_column e))
    (λstop.
      stop_of_divides tab_size (expand_column e) (expand_on_stop_divides tab_size e valid stop))
    (λstop. expand_divides_on_stop tab_size e valid (stop_true tab_size (expand_column e) stop))

theorem single_bridge
      (tab_size : Nat) (e : ExpandState) (h : Nat) (valid : coherent tab_size e)
    : Equal Bool (held_at tab_size (expand_column e) h) (held_single tab_size e h) =
  cong
    Bool
    Bool
    (on_stop tab_size (expand_column e))
    (expand_on_stop e)
    (bool_and (is_one h))
    (sym
      Bool
      (expand_on_stop e)
      (on_stop tab_size (expand_column e))
      (stop_bridge tab_size e valid))

theorem after_bridge
      (tab_size : Nat) (e : ExpandState) (b : UInt8) (valid : coherent tab_size e)
    : Equal Bool
        (on_stop tab_size (column_after tab_size e b))
        (expand_on_stop (next_expand (expand_byte False tab_size e b))) =
  sym
    Bool
    (expand_on_stop (next_expand (expand_byte False tab_size e b)))
    (on_stop tab_size (column_after tab_size e b))
    (stop_bridge
      tab_size
      (next_expand (expand_byte False tab_size e b))
      (expand_preserves_coherence False tab_size e b valid))

theorem coh_move
      (tab_size : Nat) (e : ExpandState) (c : Nat) (l : Bool)
    : coherent tab_size e
      → Equal Nat (expand_column e) c
      → coherent tab_size (MkExpandState c (state_cache e) l) =
  match e {
    MkExpandState c0 t0 l0 ↦
      λvalid. λcol. J (λx _. coherent tab_size (MkExpandState x t0 l)) valid col
  }

theorem run_column
      (f : Classifiers) (tab_size : Nat) (k : Nat)
    : (e : ExpandState)
      → Equal Nat
        (expand_column (next_expand (expand_step False tab_size e (held_spaces k))))
        (add (expand_column e) k) =
  match k {
    Zero ↦ λe. Refl;
    Suc k2 ↦
      λe.
        match e {
          MkExpandState c t l ↦
            let
              first = expand_byte False tab_size (MkExpandState c t l) expand_sp;
              after = next_expand first
            in
              trans
                Nat
                (expand_column (next_expand (expand_from tab_size (held_spaces k2) first)))
                (expand_column
                  (next_expand (expand_step False tab_size after (held_spaces k2))))
                (add c (Suc k2))
                (cong
                  ExpandState
                  Nat
                  (next_expand (expand_from tab_size (held_spaces k2) first))
                  (next_expand (expand_step False tab_size after (held_spaces k2)))
                  expand_column
                  (expand_from_next tab_size (held_spaces k2) first))
                (trans
                  Nat
                  (expand_column
                    (next_expand (expand_step False tab_size after (held_spaces k2))))
                  (add (expand_column after) k2)
                  (add c (Suc k2))
                  (run_column f tab_size k2 after)
                  (trans
                    Nat
                    (add (expand_column after) k2)
                    (add (Suc c) k2)
                    (add c (Suc k2))
                    (cong
                      Nat
                      Nat
                      (expand_column after)
                      (Suc c)
                      (λx. add x k2)
                      (other_fields
                        tab_size
                        c
                        t
                        l
                        expand_sp
                        (sp_not_newline_of f)
                        (sp_not_backspace_of f)
                        (sp_not_tab_of f)).2.1)
                    ((proof suc_l for add) c k2)))
        }
  }

theorem rep_coherent
      (f : Classifiers) (tab_size : Nat) (c : Nat) (l : Bool)
    : coherent tab_size (rep tab_size c l) =
  coh_move
    tab_size
    (next_expand (expand_step False tab_size expand_start (held_spaces c)))
    c
    l
    (steps_coherent tab_size (held_spaces c) expand_start (expand_start_coherent tab_size))
    (trans
      Nat
      (expand_column (next_expand (expand_step False tab_size expand_start (held_spaces c))))
      (add Zero c)
      c
      (run_column f tab_size c expand_start)
      ((proof zero_l for add) c))
```

### Steps and columns

`unexpand_state` and `state_column` read a step's state and a state's
expansion state. `unexpand_from` is the step over the rest of a chunk after
one byte, and `expand_from` is the same shape for `Data.Text.Expand`. Every
arm of `unexpand_rule` stores the `next` state it is given, so `byte_column`
holds for one byte by cases, and `column_agree` extends it to a chunk by
induction.

```ken
fn unexpand_state (step : UnexpandStep) : UnexpandState =
  match step {
    MkUnexpandStep emitted s ↦ s
  }

fn state_column (s : UnexpandState) : ExpandState =
  match s {
    MkUnexpandState e h p ↦ e
  }

fn unexpand_glue (e1 : List UInt8) (step : UnexpandStep) : UnexpandStep =
  match step {
    MkUnexpandStep e2 s2 ↦ MkUnexpandStep (list_append UInt8 e1 e2) s2
  }

fn unexpand_from
      (all : Bool) (tab_size : Nat) (rest : List UInt8) (step : UnexpandStep)
    : UnexpandStep =
  match step {
    MkUnexpandStep e1 s1 ↦ unexpand_glue e1 (unexpand_step all tab_size s1 rest)
  }

fn expand_emissions (step : ExpandStep) : List UInt8 =
  match step {
    MkExpandStep emitted s ↦ emitted
  }

fn expand_glue (e1 : List UInt8) (step : ExpandStep) : ExpandStep =
  match step {
    MkExpandStep e2 s2 ↦ MkExpandStep (list_append UInt8 e1 e2) s2
  }

fn expand_from (tab_size : Nat) (rest : List UInt8) (step : ExpandStep) : ExpandStep =
  match step {
    MkExpandStep e1 s1 ↦ expand_glue e1 (expand_step False tab_size s1 rest)
  }

theorem rule_column
      (b : UInt8)
      (next : ExpandState)
      (h : Nat)
      (p : Bool)
      (sp : Bool)
      (tab : Bool)
      (eligible : Bool)
      (single : Bool)
      (stop : Bool)
    : Equal ExpandState
        (state_column (unexpand_state (unexpand_rule b next h p sp tab eligible single stop)))
        next =
  match sp {
    True ↦
      match eligible {
        True ↦
          match single {
            True ↦
              match stop {
                True ↦ Refl;
                False ↦ Refl
              };
            False ↦
              match stop {
                True ↦
                  match p {
                    True ↦ Refl;
                    False ↦ Refl
                  };
                False ↦ Refl
              }
          };
        False ↦ Refl
      };
    False ↦
      match tab {
        True ↦
          match eligible {
            True ↦
              match single {
                True ↦ Refl;
                False ↦ Refl
              };
            False ↦ Refl
          };
        False ↦ Refl
      }
  }

theorem byte_column
      (all : Bool) (tab_size : Nat) (s : UnexpandState) (b : UInt8)
    : Equal ExpandState
        (state_column (unexpand_state (unexpand_byte all tab_size s b)))
        (next_expand (expand_byte False tab_size (state_column s) b)) =
  match s {
    MkUnexpandState e h p ↦
      rule_column
        b
        (next_expand (expand_byte False tab_size e b))
        h
        p
        (input_sp b)
        (is_tab b)
        (bool_or all (expand_leading e))
        (held_single tab_size e h)
        (expand_on_stop (next_expand (expand_byte False tab_size e b)))
  }

theorem glue_column
      (e1 : List UInt8) (step : UnexpandStep)
    : Equal ExpandState
        (unexpand_column_state (unexpand_glue e1 step))
        (unexpand_column_state step) =
  match step {
    MkUnexpandStep e2 s2 ↦
      match s2 {
        MkUnexpandState e h p ↦ Refl
      }
  }

theorem from_column
      (all : Bool) (tab_size : Nat) (rest : List UInt8) (step : UnexpandStep)
    : Equal ExpandState
        (unexpand_column_state (unexpand_from all tab_size rest step))
        (unexpand_column_state (unexpand_step all tab_size (unexpand_state step) rest)) =
  match step {
    MkUnexpandStep e1 s1 ↦ glue_column e1 (unexpand_step all tab_size s1 rest)
  }

theorem expand_glue_next
      (e1 : List UInt8) (step : ExpandStep)
    : Equal ExpandState (next_expand (expand_glue e1 step)) (next_expand step) =
  match step {
    MkExpandStep e2 s2 ↦ Refl
  }

theorem expand_from_next
      (tab_size : Nat) (rest : List UInt8) (step : ExpandStep)
    : Equal ExpandState
        (next_expand (expand_from tab_size rest step))
        (next_expand (expand_step False tab_size (next_expand step) rest)) =
  match step {
    MkExpandStep e1 s1 ↦ expand_glue_next e1 (expand_step False tab_size s1 rest)
  }

theorem column_agree
      (all : Bool) (tab_size : Nat) (xs : List UInt8)
    : (s : UnexpandState)
      → Equal ExpandState
        (unexpand_column_state (unexpand_step all tab_size s xs))
        (next_expand (expand_step False tab_size (state_column s) xs)) =
  match xs {
    Nil ↦
      λs.
        match s {
          MkUnexpandState e h p ↦ Refl
        };
    Cons b rest ↦
      λs.
        let
          byte = unexpand_byte all tab_size s b;
          after = next_expand (expand_byte False tab_size (state_column s) b)
        in
          trans
            ExpandState
            (unexpand_column_state (unexpand_from all tab_size rest byte))
            (next_expand (expand_step False tab_size after rest))
            (next_expand
              (expand_from tab_size rest (expand_byte False tab_size (state_column s) b)))
            (trans
              ExpandState
              (unexpand_column_state (unexpand_from all tab_size rest byte))
              (unexpand_column_state (unexpand_step all tab_size (unexpand_state byte) rest))
              (next_expand (expand_step False tab_size after rest))
              (from_column all tab_size rest byte)
              (trans
                ExpandState
                (unexpand_column_state (unexpand_step all tab_size (unexpand_state byte) rest))
                (next_expand
                  (expand_step False tab_size (state_column (unexpand_state byte)) rest))
                (next_expand (expand_step False tab_size after rest))
                (column_agree all tab_size rest (unexpand_state byte))
                (cong
                  ExpandState
                  ExpandState
                  (state_column (unexpand_state byte))
                  after
                  (λe. next_expand (expand_step False tab_size e rest))
                  (byte_column all tab_size s b))))
            (sym
              ExpandState
              (next_expand
                (expand_from tab_size rest (expand_byte False tab_size (state_column s) b)))
              (next_expand (expand_step False tab_size after rest))
              (expand_from_next tab_size rest (expand_byte False tab_size (state_column s) b)))
  }
```

### Chunked steps

The chunk proof follows the expansion chunk proof: by induction on the first
chunk, the emissions and the state of the joined steps agree with one step
over the concatenation.

```ken
theorem uglue_emissions
      (e1 : List UInt8) (st : UnexpandStep)
    : Equal
        (List UInt8)
        (unexpand_emissions (unexpand_glue e1 st))
        (list_append UInt8 e1 (unexpand_emissions st)) =
  match st {
    MkUnexpandStep e2 s2 ↦ Refl
  }

theorem uglue_state
      (e1 : List UInt8) (st : UnexpandStep)
    : Equal UnexpandState (unexpand_state (unexpand_glue e1 st)) (unexpand_state st) =
  match st {
    MkUnexpandStep e2 s2 ↦ Refl
  }

theorem ujoin_emissions
      (all : Bool) (tab_size : Nat) (rest : List UInt8) (st : UnexpandStep)
    : Equal
        (List UInt8)
        (unexpand_emissions (unexpand_from all tab_size rest st))
        (list_append
          UInt8
          (unexpand_emissions st)
          (unexpand_emissions (unexpand_step all tab_size (unexpand_state st) rest))) =
  match st {
    MkUnexpandStep e1 s1 ↦ uglue_emissions e1 (unexpand_step all tab_size s1 rest)
  }

theorem ujoin_state
      (all : Bool) (tab_size : Nat) (rest : List UInt8) (st : UnexpandStep)
    : Equal UnexpandState
        (unexpand_state (unexpand_from all tab_size rest st))
        (unexpand_state (unexpand_step all tab_size (unexpand_state st) rest)) =
  match st {
    MkUnexpandStep e1 s1 ↦ uglue_state e1 (unexpand_step all tab_size s1 rest)
  }

theorem uchunk_emissions
      (all : Bool) (tab_size : Nat) (b : List UInt8) (a : List UInt8)
    : (s : UnexpandState)
      → Equal
        (List UInt8)
        (unexpand_emissions (unexpand_step all tab_size s (list_append UInt8 a b)))
        (list_append
          UInt8
          (unexpand_emissions (unexpand_step all tab_size s a))
          (unexpand_emissions
            (unexpand_step all tab_size (unexpand_state (unexpand_step all tab_size s a)) b))) =
  match a {
    Nil ↦ λs. Refl;
    Cons x rest ↦
      λs.
        let
          byte = unexpand_byte all tab_size s x;
          after = unexpand_state byte;
          middle = unexpand_step all tab_size after rest;
          tail_out = unexpand_emissions (unexpand_step all tab_size (unexpand_state middle) b)
        in
          trans
            (List UInt8)
            (unexpand_emissions (unexpand_from all tab_size (list_append UInt8 rest b) byte))
            (list_append
              UInt8
              (unexpand_emissions byte)
              (list_append UInt8 (unexpand_emissions middle) tail_out))
            (list_append
              UInt8
              (unexpand_emissions (unexpand_from all tab_size rest byte))
              (unexpand_emissions
                (unexpand_step
                  all
                  tab_size
                  (unexpand_state (unexpand_from all tab_size rest byte))
                  b)))
            (trans
              (List UInt8)
              (unexpand_emissions (unexpand_from all tab_size (list_append UInt8 rest b) byte))
              (list_append
                UInt8
                (unexpand_emissions byte)
                (unexpand_emissions
                  (unexpand_step all tab_size after (list_append UInt8 rest b))))
              (list_append
                UInt8
                (unexpand_emissions byte)
                (list_append UInt8 (unexpand_emissions middle) tail_out))
              (ujoin_emissions all tab_size (list_append UInt8 rest b) byte)
              (cong
                (List UInt8)
                (List UInt8)
                (unexpand_emissions
                  (unexpand_step all tab_size after (list_append UInt8 rest b)))
                (list_append UInt8 (unexpand_emissions middle) tail_out)
                (list_append UInt8 (unexpand_emissions byte))
                (uchunk_emissions all tab_size b rest after)))
            (trans
              (List UInt8)
              (list_append
                UInt8
                (unexpand_emissions byte)
                (list_append UInt8 (unexpand_emissions middle) tail_out))
              (list_append
                UInt8
                (list_append UInt8 (unexpand_emissions byte) (unexpand_emissions middle))
                tail_out)
              (list_append
                UInt8
                (unexpand_emissions (unexpand_from all tab_size rest byte))
                (unexpand_emissions
                  (unexpand_step
                    all
                    tab_size
                    (unexpand_state (unexpand_from all tab_size rest byte))
                    b)))
              (sym
                (List UInt8)
                (list_append
                  UInt8
                  (list_append UInt8 (unexpand_emissions byte) (unexpand_emissions middle))
                  tail_out)
                (list_append
                  UInt8
                  (unexpand_emissions byte)
                  (list_append UInt8 (unexpand_emissions middle) tail_out))
                ((proof assoc for list_append)
                  UInt8
                  (unexpand_emissions byte)
                  (unexpand_emissions middle)
                  tail_out))
              (uappend_both
                (list_append UInt8 (unexpand_emissions byte) (unexpand_emissions middle))
                (unexpand_emissions (unexpand_from all tab_size rest byte))
                tail_out
                (unexpand_emissions
                  (unexpand_step
                    all
                    tab_size
                    (unexpand_state (unexpand_from all tab_size rest byte))
                    b))
                (sym
                  (List UInt8)
                  (unexpand_emissions (unexpand_from all tab_size rest byte))
                  (list_append UInt8 (unexpand_emissions byte) (unexpand_emissions middle))
                  (ujoin_emissions all tab_size rest byte))
                (cong
                  UnexpandState
                  (List UInt8)
                  (unexpand_state middle)
                  (unexpand_state (unexpand_from all tab_size rest byte))
                  (λstate. unexpand_emissions (unexpand_step all tab_size state b))
                  (sym
                    UnexpandState
                    (unexpand_state (unexpand_from all tab_size rest byte))
                    (unexpand_state middle)
                    (ujoin_state all tab_size rest byte)))))
  }

theorem uappend_both
      (x1 : List UInt8)
      (x2 : List UInt8)
      (y1 : List UInt8)
      (y2 : List UInt8)
      (ex : Equal (List UInt8) x1 x2)
      (ey : Equal (List UInt8) y1 y2)
    : Equal (List UInt8) (list_append UInt8 x1 y1) (list_append UInt8 x2 y2) =
  J
    (λx _. Equal (List UInt8) (list_append UInt8 x1 y1) (list_append UInt8 x y2))
    (cong (List UInt8) (List UInt8) y1 y2 (list_append UInt8 x1) ey)
    ex

theorem uchunk_state
      (all : Bool) (tab_size : Nat) (b : List UInt8) (a : List UInt8)
    : (s : UnexpandState)
      → Equal UnexpandState
        (unexpand_state (unexpand_step all tab_size s (list_append UInt8 a b)))
        (unexpand_state
          (unexpand_step all tab_size (unexpand_state (unexpand_step all tab_size s a)) b)) =
  match a {
    Nil ↦ λs. Refl;
    Cons x rest ↦
      λs.
        let
          byte = unexpand_byte all tab_size s x;
          after = unexpand_state byte;
          middle = unexpand_step all tab_size after rest
        in
          trans
            UnexpandState
            (unexpand_state (unexpand_from all tab_size (list_append UInt8 rest b) byte))
            (unexpand_state (unexpand_step all tab_size (unexpand_state middle) b))
            (unexpand_state
              (unexpand_step
                all
                tab_size
                (unexpand_state (unexpand_from all tab_size rest byte))
                b))
            (trans
              UnexpandState
              (unexpand_state (unexpand_from all tab_size (list_append UInt8 rest b) byte))
              (unexpand_state (unexpand_step all tab_size after (list_append UInt8 rest b)))
              (unexpand_state (unexpand_step all tab_size (unexpand_state middle) b))
              (ujoin_state all tab_size (list_append UInt8 rest b) byte)
              (uchunk_state all tab_size b rest after))
            (cong
              UnexpandState
              UnexpandState
              (unexpand_state middle)
              (unexpand_state (unexpand_from all tab_size rest byte))
              (λstate. unexpand_state (unexpand_step all tab_size state b))
              (sym
                UnexpandState
                (unexpand_state (unexpand_from all tab_size rest byte))
                (unexpand_state middle)
                (ujoin_state all tab_size rest byte)))
  }

theorem ustep_parts
      (st : UnexpandStep)
    : Equal UnexpandStep st (MkUnexpandStep (unexpand_emissions st) (unexpand_state st)) =
  match st {
    MkUnexpandStep e s ↦ Refl
  }

theorem ustep_from_parts
      (e1 : List UInt8)
      (e2 : List UInt8)
      (n1 : UnexpandState)
      (n2 : UnexpandState)
      (ee : Equal (List UInt8) e1 e2)
      (en : Equal UnexpandState n1 n2)
    : Equal UnexpandStep (MkUnexpandStep e1 n1) (MkUnexpandStep e2 n2) =
  J
    (λe _. Equal UnexpandStep (MkUnexpandStep e1 n1) (MkUnexpandStep e n2))
    (cong UnexpandState UnexpandStep n1 n2 (MkUnexpandStep e1) en)
    ee
```

### One step at a time

These proofs compute the rules from input classifications alone. `sp_fact`
transports a fact about `expand_sp` to an input byte that tests equal to it.
`first_space_preserves` shows that an SP input keeps the leading flag, given
the classifier facts about SP that L1 also takes. It supplies the `kept`
premise of `unexpand_single_blank`.

```ken
theorem not_and_true (x : Bool) : IsTrue (bool_not x) → IsTrue (bool_not (bool_and x True)) =
  match x {
    True ↦ λh. absurd h;
    False ↦ λh. Proved
  }

theorem and_true_right (l : Bool) (x : Bool) : IsTrue x → Equal Bool (bool_and l x) l =
  match l {
    True ↦ λh. h;
    False ↦ λh. Proved
  }

theorem sp_fact
      (test : UInt8 → Bool)
      (b : UInt8)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (holds : IsTrue (test expand_sp))
    : IsTrue (test b) =
  J
    (λx _. IsTrue (test x))
    holds
    (sym UInt8 b expand_sp (uint8_deceq_sound b expand_sp sp_input))

theorem first_space_preserves
      (tab_size : Nat)
      (e : ExpandState)
      (b : UInt8)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (sp_not_newline : IsTrue (bool_not (is_newline expand_sp)))
      (sp_not_backspace : IsTrue (bool_not (is_backspace expand_sp)))
      (sp_not_tab : IsTrue (bool_not (is_tab expand_sp)))
      (sp_blank : IsTrue (is_blank expand_sp))
    : Equal Bool
        (expand_leading (next_expand (expand_byte False tab_size e b)))
        (expand_leading e) =
  match e {
    MkExpandState c t l ↦
      trans
        Bool
        (expand_leading (next_expand (expand_byte False tab_size (MkExpandState c t l) b)))
        (bool_and l (is_blank b))
        l
        (other_fields
          tab_size
          c
          t
          l
          b
          (sp_fact (λx.bool_not (is_newline x)) b sp_input sp_not_newline)
          (sp_fact (λx.bool_not (is_backspace x)) b sp_input sp_not_backspace)
          (sp_fact (λx.bool_not (is_tab x)) b sp_input sp_not_tab)).2.2
        (and_true_right l (is_blank b) (sp_fact is_blank b sp_input sp_blank))
  }

theorem two_byte_emissions
      (all : Bool) (tab_size : Nat) (s : UnexpandState) (x : UInt8) (y : UInt8)
    : Equal
        (List UInt8)
        (unexpand_emissions
          (unexpand_step all tab_size s (Cons UInt8 x (Cons UInt8 y (Nil UInt8)))))
        (list_append
          UInt8
          (unexpand_emissions (unexpand_byte all tab_size s x))
          (list_append
            UInt8
            (unexpand_emissions
              (unexpand_byte all tab_size (unexpand_state (unexpand_byte all tab_size s x)) y))
            (Nil UInt8))) =
  let
    first = unexpand_byte all tab_size s x;
    second = unexpand_byte all tab_size (unexpand_state first) y
  in
    trans
      (List UInt8)
      (unexpand_emissions (unexpand_from all tab_size (Cons UInt8 y (Nil UInt8)) first))
      (list_append
        UInt8
        (unexpand_emissions first)
        (unexpand_emissions
          (unexpand_step all tab_size (unexpand_state first) (Cons UInt8 y (Nil UInt8)))))
      (list_append
        UInt8
        (unexpand_emissions first)
        (list_append UInt8 (unexpand_emissions second) (Nil UInt8)))
      (ujoin_emissions all tab_size (Cons UInt8 y (Nil UInt8)) first)
      (cong
        (List UInt8)
        (List UInt8)
        (unexpand_emissions
          (unexpand_step all tab_size (unexpand_state first) (Cons UInt8 y (Nil UInt8))))
        (list_append UInt8 (unexpand_emissions second) (Nil UInt8))
        (list_append UInt8 (unexpand_emissions first))
        (ujoin_emissions all tab_size (Nil UInt8) second))

theorem first_held
      (b : UInt8) (next : ExpandState) (sp : Bool) (tab : Bool) (eligible : Bool) (stop : Bool)
    : IsTrue sp
      → IsTrue eligible
      → IsTrue stop
      → Equal UnexpandStep
        (unexpand_rule b next Zero False sp tab eligible False stop)
        (MkUnexpandStep (Nil UInt8) (MkUnexpandState next (Suc Zero) True)) =
  match sp {
    True ↦
      λhs.
        match eligible {
          True ↦
            λhe.
              match stop {
                True ↦ λht. Refl;
                False ↦ λht. absurd ht
              };
          False ↦ λhe. absurd he
        };
    False ↦ λhs. absurd hs
  }

theorem second_flushes
      (b : UInt8)
      (next : ExpandState)
      (h : Nat)
      (p : Bool)
      (sp : Bool)
      (tab : Bool)
      (eligible : Bool)
      (single : Bool)
      (stop : Bool)
    : IsTrue (bool_not (bool_or sp tab))
      → Equal
        (List UInt8)
        (unexpand_emissions (unexpand_rule b next h p sp tab eligible single stop))
        (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8))) =
  match sp {
    True ↦ λnonblank. absurd nonblank;
    False ↦
      match tab {
        True ↦ λnonblank. absurd nonblank;
        False ↦ λnonblank. Refl
      }
  }

theorem second_converts
      (b : UInt8)
      (next : ExpandState)
      (sp : Bool)
      (tab : Bool)
      (eligible : Bool)
      (single : Bool)
      (stop : Bool)
    : IsTrue (bool_or sp tab)
      → IsTrue eligible
      → IsTrue single
      → starts_with_unexpand_ht
        (list_append
          UInt8
          (Nil UInt8)
          (list_append
            UInt8
            (unexpand_emissions
              (unexpand_rule b next (Suc Zero) True sp tab eligible single stop))
            (Nil UInt8))) =
  match sp {
    True ↦
      λblank.
        match eligible {
          True ↦
            λhe.
              match single {
                True ↦
                  λhs.
                    match stop {
                      True ↦ Proved;
                      False ↦ Proved
                    };
                False ↦ λhs. absurd hs
              };
          False ↦ λhe. absurd he
        };
    False ↦
      match tab {
        True ↦
          λblank.
            match eligible {
              True ↦
                λhe.
                  match single {
                    True ↦ λhs. Proved;
                    False ↦ λhs. absurd hs
                  };
              False ↦ λhe. absurd he
            };
        False ↦ λblank. absurd blank
      }
  }

fn after_first
      (all : Bool) (tab_size : Nat) (following : UInt8) (step : UnexpandStep)
    : List UInt8 =
  list_append
    UInt8
    (unexpand_emissions step)
    (list_append
      UInt8
      (unexpand_emissions (unexpand_byte all tab_size (unexpand_state step) following))
      (Nil UInt8))

fn after_held
      (all : Bool) (tab_size : Nat) (following : UInt8) (next : ExpandState)
    : List UInt8 =
  after_first
    all
    tab_size
    following
    (MkUnexpandStep (Nil UInt8) (MkUnexpandState next (Suc Zero) True))

theorem l5_first
      (all : Bool)
      (tab_size : Nat)
      (e : ExpandState)
      (b : UInt8)
      (following : UInt8)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (eligible : IsTrue (bool_or all (expand_leading e)))
      (stop : IsTrue (expand_on_stop (next_expand (expand_byte False tab_size e b))))
    : Equal
        (List UInt8)
        (l5_emissions all tab_size e b following)
        (after_held all tab_size following (next_expand (expand_byte False tab_size e b))) =
  let
    start = MkUnexpandState e Zero False;
    next = next_expand (expand_byte False tab_size e b)
  in
    trans
      (List UInt8)
      (l5_emissions all tab_size e b following)
      (after_first all tab_size following (unexpand_byte all tab_size start b))
      (after_held all tab_size following next)
      (two_byte_emissions all tab_size start b following)
      (cong
        UnexpandStep
        (List UInt8)
        (unexpand_byte all tab_size start b)
        (MkUnexpandStep (Nil UInt8) (MkUnexpandState next (Suc Zero) True))
        (after_first all tab_size following)
        (first_held
          b
          next
          (input_sp b)
          (is_tab b)
          (bool_or all (expand_leading e))
          (expand_on_stop next)
          sp_input
          eligible
          stop))

theorem rule_converts
      (b : UInt8)
      (next : ExpandState)
      (h : Nat)
      (sp : Bool)
      (tab : Bool)
      (eligible : Bool)
      (single : Bool)
      (stop : Bool)
    : IsTrue sp
      → IsTrue eligible
      → IsTrue stop
      → And
        (Equal
          (List UInt8)
          (unexpand_emissions (unexpand_rule b next h True sp tab eligible single stop))
          (l6_emissions single))
        (Equal
          Nat
          (unexpand_held (unexpand_rule b next h True sp tab eligible single stop))
          Zero) =
  match sp {
    True ↦
      λhs.
        match eligible {
          True ↦
            λhe.
              match stop {
                True ↦
                  λht.
                    match single {
                      True ↦ (Refl, Proved);
                      False ↦ (Refl, Proved)
                    };
                False ↦ λht. absurd ht
              };
          False ↦ λhe. absurd he
        };
    False ↦ λhs. absurd hs
  }

theorem rule_absorbs
      (b : UInt8)
      (next : ExpandState)
      (h : Nat)
      (p : Bool)
      (sp : Bool)
      (tab : Bool)
      (eligible : Bool)
      (single : Bool)
      (stop : Bool)
    : IsTrue (bool_not sp)
      → IsTrue tab
      → IsTrue eligible
      → IsTrue (bool_not single)
      → And
        (Equal
          (List UInt8)
          (unexpand_emissions (unexpand_rule b next h p sp tab eligible single stop))
          (Cons UInt8 b (Nil UInt8)))
        (Equal
          Nat
          (unexpand_held (unexpand_rule b next h p sp tab eligible single stop))
          Zero) =
  match sp {
    True ↦ λns. absurd ns;
    False ↦
      λns.
        match tab {
          True ↦
            λht.
              match eligible {
                True ↦
                  λhe.
                    match single {
                      True ↦ λnot_single. absurd not_single;
                      False ↦ λnot_single. (Refl, Proved)
                    };
                False ↦ λhe. absurd he
              };
          False ↦ λht. absurd ht
        }
  }

theorem rule_copies
      (b : UInt8)
      (next : ExpandState)
      (h : Nat)
      (p : Bool)
      (sp : Bool)
      (tab : Bool)
      (single : Bool)
      (stop : Bool)
    : IsTrue (bool_or sp tab)
      → Equal
        (List UInt8)
        (unexpand_emissions (unexpand_rule b next h p sp tab False single stop))
        (Cons UInt8 b (Nil UInt8)) =
  match sp {
    True ↦ λblank. Refl;
    False ↦
      match tab {
        True ↦ λblank. Refl;
        False ↦ λblank. absurd blank
      }
  }
```

### The round-trip invariant

`canonical tab_size ca la h p` is a state whose held SPs started at the anchor column
`ca` with leading flag `la`. `held_fits` says such a run is reachable: it
follows a blank, conversion is eligible there, and the run stops short of the
next stop. `round_ok` is what one byte preserves. Expanding its emissions and
then its held SPs from the anchor equals expanding the old held SPs and then
the byte, and the new state fits its own anchor. `byte_round` proves this for
every rule, `round_list` extends it to a chunk, and `unexpand_round_trip`
takes it at `unexpand_start`, where nothing is held.

```ken
fn held_fits (tab_size : Nat) (all : Bool) (ca : Nat) (la : Bool) (h : Nat) (p : Bool) : Bool =
  match h {
    Zero ↦ True;
    Suc k ↦ bool_and p (bool_and (bool_or all la) (run_fits tab_size ca k))
  }

fn run_fits (tab_size : Nat) (ca : Nat) (k : Nat) : Bool =
  match k {
    Zero ↦ True;
    Suc j ↦ lt_nat (Suc (Suc j)) (stop_distance (expand_width tab_size) ca)
  }

fn canonical (tab_size : Nat) (ca : Nat) (la : Bool) (h : Nat) (p : Bool) : UnexpandState =
  MkUnexpandState (rep tab_size (add ca h) la) h p

fn state_held (s : UnexpandState) : Nat =
  match s {
    MkUnexpandState e h p ↦ h
  }

fn state_prev (s : UnexpandState) : Bool =
  match s {
    MkUnexpandState e h p ↦ p
  }

fn anchor_after (tab_size : Nat) (ca : Nat) (la : Bool) (step : UnexpandStep) : ExpandState =
  next_expand (expand_step False tab_size (rep tab_size ca la) (unexpand_emissions step))

fn round_ok
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (h : Nat)
      (b : UInt8)
      (step : UnexpandStep)
    : Omega =
  And
    (IsTrue
      (held_fits
        tab_size
        all
        (expand_column (anchor_after tab_size ca la step))
        (expand_leading (anchor_after tab_size ca la step))
        (state_held (unexpand_state step))
        (state_prev (unexpand_state step))))
    (Equal
      ExpandStep
      (expand_step
        False
        tab_size
        (rep tab_size ca la)
        (list_append
          UInt8
          (unexpand_emissions step)
          (held_spaces (state_held (unexpand_state step)))))
      (expand_step
        False
        tab_size
        (rep tab_size ca la)
        (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))))

theorem true_not_false (x : Bool) (yes : IsTrue x) (no : Equal Bool x False) : Bottom =
  absurd (trans Bool True x False (sym Bool x True yes) no)

theorem and_true_r (x : Bool) : IsTrue x → IsTrue (bool_and x True) =
  match x {
    True ↦ λh. Proved;
    False ↦ λh. absurd h
  }

theorem space_is_sp
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (pre : List UInt8)
      (b : UInt8)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
    : Equal ExpandStep
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append UInt8 pre (Cons UInt8 expand_sp (Nil UInt8))))
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append UInt8 pre (Cons UInt8 b (Nil UInt8)))) =
  cong
    UInt8
    ExpandStep
    expand_sp
    b
    (λx.
      expand_step
        False
        tab_size
        (rep tab_size ca la)
        (list_append UInt8 pre (Cons UInt8 x (Nil UInt8))))
    (sym UInt8 b expand_sp (uint8_deceq_sound b expand_sp sp_input))

theorem spaces_then_sp
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (h : Nat)
      (b : UInt8)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
    : Equal ExpandStep
        (expand_step False tab_size (rep tab_size ca la) (held_spaces (Suc h)))
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))) =
  trans
    ExpandStep
    (expand_step False tab_size (rep tab_size ca la) (held_spaces (Suc h)))
    (expand_step
      False
      tab_size
      (rep tab_size ca la)
      (list_append UInt8 (held_spaces h) (held_spaces (Suc Zero))))
    (expand_step
      False
      tab_size
      (rep tab_size ca la)
      (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8))))
    (cong
      (List UInt8)
      ExpandStep
      (held_spaces (Suc h))
      (list_append UInt8 (held_spaces h) (held_spaces (Suc Zero)))
      (λx. expand_step False tab_size (rep tab_size ca la) x)
      (sym
        (List UInt8)
        (list_append UInt8 (held_spaces h) (held_spaces (Suc Zero)))
        (held_spaces (Suc h))
        (spaces_add h (Suc Zero))))
    (space_is_sp tab_size ca la (held_spaces h) b sp_input)

theorem other_round
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (h : Nat)
      (b : UInt8)
      (next : ExpandState)
    : round_ok all tab_size ca la h b
        (MkUnexpandStep
          (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))
          (MkUnexpandState next Zero (is_newline b))) =
  (Proved,
    cong
      (List UInt8)
      ExpandStep
      (list_append
        UInt8
        (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))
        (Nil UInt8))
      (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))
      (λx.expand_step False tab_size (rep tab_size ca la) x)
      ((proof right_unit for list_append)
        UInt8
        (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))))

theorem copy_round
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (p : Bool)
      (b : UInt8)
      (next : ExpandState)
    : (h : Nat)
      → IsTrue (held_fits tab_size all ca la h p)
      → Equal Bool (bool_or all la) False
      → round_ok all tab_size ca la h b (copy_blank b next h) =
  λh.
    match h {
      Zero ↦ λfits. λineligible. (Proved, Refl);
      Suc k ↦
        λfits.
          λineligible.
            absurd
              (true_not_false
                (bool_or all la)
                (and_left
                  (bool_or all la)
                  (run_fits tab_size ca k)
                  (and_right p (bool_and (bool_or all la) (run_fits tab_size ca k)) fits))
                ineligible)
    }

theorem absorb_round
      (f : Classifiers)
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (h : Nat)
      (b : UInt8)
      (next : ExpandState)
      (tab : IsTrue (is_tab b))
      (run : IsTrue (lt_nat h (stop_distance (expand_width tab_size) ca)))
    : round_ok all tab_size ca la h b (absorb b next) =
  (Proved,
    trans
      ExpandStep
      (expand_step False tab_size (rep tab_size ca la) (Cons UInt8 b (Nil UInt8)))
      (expand_step
        False
        tab_size
        (rep tab_size ca la)
        (held_spaces (stop_distance (expand_width tab_size) ca)))
      (expand_step
        False
        tab_size
        (rep tab_size ca la)
        (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8))))
      (input_tab_as_spaces
        f
        tab_size
        ca
        la
        b
        (stop_distance (expand_width tab_size) ca)
        tab
        Refl)
      (trans
        ExpandStep
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (held_spaces (stop_distance (expand_width tab_size) ca)))
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append
            UInt8
            (held_spaces h)
            (held_spaces (stop_distance (expand_width tab_size) (add ca h)))))
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8))))
        (cong
          (List UInt8)
          ExpandStep
          (held_spaces (stop_distance (expand_width tab_size) ca))
          (list_append
            UInt8
            (held_spaces h)
            (held_spaces (stop_distance (expand_width tab_size) (add ca h))))
          (λx.expand_step False tab_size (rep tab_size ca la) x)
          (trans
            (List UInt8)
            (held_spaces (stop_distance (expand_width tab_size) ca))
            (held_spaces (add h (stop_distance (expand_width tab_size) (add ca h))))
            (list_append
              UInt8
              (held_spaces h)
              (held_spaces (stop_distance (expand_width tab_size) (add ca h))))
            (cong
              Nat
              (List UInt8)
              (stop_distance (expand_width tab_size) ca)
              (add h (stop_distance (expand_width tab_size) (add ca h)))
              held_spaces
              (sym
                Nat
                (add h (stop_distance (expand_width tab_size) (add ca h)))
                (stop_distance (expand_width tab_size) ca)
                (distance_run (expand_width tab_size) ca h run)))
            (sym
              (List UInt8)
              (list_append
                UInt8
                (held_spaces h)
                (held_spaces (stop_distance (expand_width tab_size) (add ca h))))
              (held_spaces (add h (stop_distance (expand_width tab_size) (add ca h))))
              (spaces_add h (stop_distance (expand_width tab_size) (add ca h))))))
        (ext_prefix
          tab_size
          (rep tab_size ca la)
          (held_spaces h)
          (held_spaces (stop_distance (expand_width tab_size) (add ca h)))
          (Cons UInt8 b (Nil UInt8))
          (rep tab_size (add ca h) la)
          (spaces_next f tab_size ca la h)
          (sym
            ExpandStep
            (expand_step False tab_size (rep tab_size (add ca h) la) (Cons UInt8 b (Nil UInt8)))
            (expand_step
              False
              tab_size
              (rep tab_size (add ca h) la)
              (held_spaces (stop_distance (expand_width tab_size) (add ca h))))
            (input_tab_as_spaces
              f
              tab_size
              (add ca h)
              la
              b
              (stop_distance (expand_width tab_size) (add ca h))
              tab
              Refl)))))

theorem single_tab_round
      (f : Classifiers)
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (b : UInt8)
      (next : ExpandState)
      (one : Equal Nat (stop_distance (expand_width tab_size) ca) (Suc Zero))
    : round_ok all tab_size ca la (Suc Zero) b (with_ht (absorb b next)) =
  (Proved,
    ext_append
      tab_size
      (rep tab_size ca la)
      (Cons UInt8 unexpand_ht (Nil UInt8))
      (held_spaces (Suc Zero))
      (Cons UInt8 b (Nil UInt8))
      (ht_as_spaces f tab_size ca la (Suc Zero) one))

theorem convert_round
      (f : Classifiers)
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (h : Nat)
      (b : UInt8)
      (next : ExpandState)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (run : IsTrue (lt_nat h (stop_distance (expand_width tab_size) ca)))
      (reaches : IsTrue (is_one (stop_distance (expand_width tab_size) (add ca h))))
    : round_ok all tab_size ca la h b
        (MkUnexpandStep (Cons UInt8 unexpand_ht (Nil UInt8)) (MkUnexpandState next Zero True)) =
  (Proved,
    trans
      ExpandStep
      (expand_step False tab_size (rep tab_size ca la) (Cons UInt8 unexpand_ht (Nil UInt8)))
      (expand_step False tab_size (rep tab_size ca la) (held_spaces (Suc h)))
      (expand_step
        False
        tab_size
        (rep tab_size ca la)
        (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8))))
      (ht_as_spaces
        f
        tab_size
        ca
        la
        (Suc h)
        (trans
          Nat
          (stop_distance (expand_width tab_size) ca)
          (add h (stop_distance (expand_width tab_size) (add ca h)))
          (Suc h)
          (sym
            Nat
            (add h (stop_distance (expand_width tab_size) (add ca h)))
            (stop_distance (expand_width tab_size) ca)
            (distance_run (expand_width tab_size) ca h run))
          (cong
            Nat
            Nat
            (stop_distance (expand_width tab_size) (add ca h))
            (Suc Zero)
            (add h)
            (one_of_is_one (stop_distance (expand_width tab_size) (add ca h)) reaches))))
      (spaces_then_sp tab_size ca la h b sp_input))

theorem hold_round
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (b : UInt8)
      (next : ExpandState)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (eligible : IsTrue (bool_or all la))
    : (h : Nat)
      → IsTrue (held_fits tab_size all ca la h False)
      → round_ok all tab_size ca la h b (space_rule next h False True) =
  λh.
    match h {
      Zero ↦
        λfits.
          (and_true_r (bool_or all la) eligible,
            space_is_sp tab_size ca la (Nil UInt8) b sp_input);
      Suc k ↦ λfits. absurd fits
    }

theorem grow_fits
      (tab_size : Nat) (all : Bool) (ca : Nat) (la : Bool) (eligible : IsTrue (bool_or all la))
    : (h : Nat)
      → IsTrue (lt_nat (Suc h) (stop_distance (expand_width tab_size) ca))
      → IsTrue (held_fits tab_size all ca la (Suc h) True) =
  λh.
    match h {
      Zero ↦ λbound. and_true_r (bool_or all la) eligible;
      Suc j ↦
        λbound.
          and_true
            (bool_or all la)
            (lt_nat (Suc (Suc j)) (stop_distance (expand_width tab_size) ca))
            eligible
            bound
    }

theorem grow_round
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (h : Nat)
      (b : UInt8)
      (next : ExpandState)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (eligible : IsTrue (bool_or all la))
      (run : IsTrue (lt_nat h (stop_distance (expand_width tab_size) ca)))
      (open : Equal Bool (is_one (stop_distance (expand_width tab_size) (add ca h))) False)
    : round_ok all tab_size ca la h b
        (MkUnexpandStep (Nil UInt8) (MkUnexpandState next (Suc h) True)) =
  (grow_fits
    tab_size
    all
    ca
    la
    eligible
    h
    (distance_grows (expand_width tab_size) ca h run open),
    spaces_then_sp tab_size ca la h b sp_input)

theorem single_convert_round
      (f : Classifiers)
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (b : UInt8)
      (next : ExpandState)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (one : Equal Nat (stop_distance (expand_width tab_size) ca) (Suc Zero))
      (again : Equal Nat (stop_distance (expand_width tab_size) (Suc ca)) (Suc Zero))
    : round_ok all tab_size ca la
        (Suc Zero)
        b
        (MkUnexpandStep
          (Cons UInt8 unexpand_ht (Cons UInt8 unexpand_ht (Nil UInt8)))
          (MkUnexpandState next Zero True)) =
  let
    a = rep tab_size ca la;
    ht = Cons UInt8 unexpand_ht (Nil UInt8);
    sp = held_spaces (Suc Zero)
  in
    (Proved,
      trans
        ExpandStep
        (expand_step False tab_size a (list_append UInt8 ht ht))
        (expand_step False tab_size a (list_append UInt8 sp ht))
        (expand_step False tab_size a (list_append UInt8 sp (Cons UInt8 b (Nil UInt8))))
        (ext_append tab_size a ht sp ht (ht_as_spaces f tab_size ca la (Suc Zero) one))
        (trans
          ExpandStep
          (expand_step False tab_size a (list_append UInt8 sp ht))
          (expand_step False tab_size a (list_append UInt8 sp sp))
          (expand_step False tab_size a (list_append UInt8 sp (Cons UInt8 b (Nil UInt8))))
          (ext_prefix
            tab_size
            a
            sp
            ht
            sp
            (rep tab_size (Suc ca) la)
            (spaces_next f tab_size ca la (Suc Zero))
            (ht_as_spaces f tab_size (Suc ca) la (Suc Zero) again))
          (space_is_sp tab_size ca la sp b sp_input)))

theorem single_hold_round
      (f : Classifiers)
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (b : UInt8)
      (next : ExpandState)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (eligible : IsTrue (bool_or all la))
      (one : Equal Nat (stop_distance (expand_width tab_size) ca) (Suc Zero))
    : round_ok all tab_size ca la
        (Suc Zero)
        b
        (MkUnexpandStep
          (Cons UInt8 unexpand_ht (Nil UInt8))
          (MkUnexpandState next (Suc Zero) True)) =
  let
    a = rep tab_size ca la;
    ht = Cons UInt8 unexpand_ht (Nil UInt8);
    sp = held_spaces (Suc Zero);
    as_spaces = ht_as_spaces f tab_size ca la (Suc Zero) one
  in
    (J
      (λx _.IsTrue (bool_and (bool_or all x) True))
      (and_true_r (bool_or all la) eligible)
      (sym
        Bool
        (expand_leading (next_expand (expand_step False tab_size a ht)))
        la
        (cong
          ExpandState
          Bool
          (next_expand (expand_step False tab_size a ht))
          (rep tab_size (add ca (Suc Zero)) la)
          expand_leading
          (trans
            ExpandState
            (next_expand (expand_step False tab_size a ht))
            (next_expand (expand_step False tab_size a sp))
            (rep tab_size (add ca (Suc Zero)) la)
            (cong
              ExpandStep
              ExpandState
              (expand_step False tab_size a ht)
              (expand_step False tab_size a sp)
              next_expand
              as_spaces)
            (spaces_next f tab_size ca la (Suc Zero))))),
      trans
        ExpandStep
        (expand_step False tab_size a (list_append UInt8 ht sp))
        (expand_step False tab_size a (list_append UInt8 sp sp))
        (expand_step False tab_size a (list_append UInt8 sp (Cons UInt8 b (Nil UInt8))))
        (ext_append tab_size a ht sp sp as_spaces)
        (space_is_sp tab_size ca la sp b sp_input))

theorem stop_after_space
      (f : Classifiers)
      (tab_size : Nat)
      (c : Nat)
      (la : Bool)
      (b : UInt8)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (stop : Bool)
      (at_stop : Equal
        Bool
        (on_stop tab_size (column_after tab_size (rep tab_size c la) b))
        stop)
    : Equal Bool (is_one (stop_distance (expand_width tab_size) c)) stop =
  trans
    Bool
    (is_one (stop_distance (expand_width tab_size) c))
    (on_stop tab_size (column_after tab_size (rep tab_size c la) b))
    stop
    (cong
      ExpandStep
      Bool
      (MkExpandStep (Cons UInt8 b (Nil UInt8)) (rep tab_size (Suc c) la))
      (expand_byte False tab_size (rep tab_size c la) b)
      (λst. on_stop tab_size (expand_column (next_expand st)))
      (sym
        ExpandStep
        (expand_byte False tab_size (rep tab_size c la) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) (rep tab_size (Suc c) la))
        (sp_input_step f tab_size c la b sp_input)))
    at_stop

theorem stop_round
      (f : Classifiers)
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (h : Nat)
      (b : UInt8)
      (next : ExpandState)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (eligible : IsTrue (bool_or all la))
      (run : IsTrue (lt_nat h (stop_distance (expand_width tab_size) ca)))
      (reaches : IsTrue (is_one (stop_distance (expand_width tab_size) (add ca h))))
    : (p : Bool)
      → IsTrue (held_fits tab_size all ca la h p)
      → round_ok all tab_size ca la h b (space_rule next h p True) =
  λp.
    match p {
      True ↦ λfits. convert_round f all tab_size ca la h b next sp_input run reaches;
      False ↦ λfits. hold_round all tab_size ca la b next sp_input eligible h fits
    }

theorem round_open
      (f : Classifiers)
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (b : UInt8)
      (h : Nat)
      (p : Bool)
      (run : IsTrue (lt_nat h (stop_distance (expand_width tab_size) ca)))
      (fits : IsTrue (held_fits tab_size all ca la h p))
    : (sp : Bool)
      → Equal Bool (input_sp b) sp
      → (tab : Bool)
      → Equal Bool (is_tab b) tab
      → (eligible : Bool)
      → Equal Bool (bool_or all la) eligible
      → (stop : Bool)
      → Equal Bool
        (on_stop tab_size (column_after tab_size (rep tab_size (add ca h) la) b))
        stop
      → round_ok all tab_size ca la h b
        (unexpand_rule
          b
          (next_expand (expand_byte False tab_size (rep tab_size (add ca h) la) b))
          h
          p
          sp
          tab
          eligible
          False
          stop) =
  λsp.
    match sp {
      True ↦
        λes.
          λtab.
            λet.
              λeligible.
                match eligible {
                  True ↦
                    λee.
                      λstop.
                        match stop {
                          True ↦
                            λest.
                              stop_round
                                f
                                all
                                tab_size
                                ca
                                la
                                h
                                b
                                (next_expand
                                  (expand_byte False tab_size (rep tab_size (add ca h) la) b))
                                es
                                ee
                                run
                                (stop_after_space f tab_size (add ca h) la b es True est)
                                p
                                fits;
                          False ↦
                            λest.
                              grow_round
                                all
                                tab_size
                                ca
                                la
                                h
                                b
                                (next_expand
                                  (expand_byte False tab_size (rep tab_size (add ca h) la) b))
                                es
                                ee
                                run
                                (stop_after_space f tab_size (add ca h) la b es False est)
                        };
                  False ↦
                    λee.
                      λstop.
                        λest.
                          copy_round
                            all
                            tab_size
                            ca
                            la
                            p
                            b
                            (next_expand
                              (expand_byte False tab_size (rep tab_size (add ca h) la) b))
                            h
                            fits
                            ee
                };
      False ↦
        λes.
          λtab.
            match tab {
              True ↦
                λet.
                  λeligible.
                    match eligible {
                      True ↦
                        λee.
                          λstop.
                            λest.
                              absorb_round
                                f
                                all
                                tab_size
                                ca
                                la
                                h
                                b
                                (next_expand
                                  (expand_byte False tab_size (rep tab_size (add ca h) la) b))
                                et
                                run;
                      False ↦
                        λee.
                          λstop.
                            λest.
                              copy_round
                                all
                                tab_size
                                ca
                                la
                                p
                                b
                                (next_expand
                                  (expand_byte False tab_size (rep tab_size (add ca h) la) b))
                                h
                                fits
                                ee
                    };
              False ↦
                λet.
                  λeligible.
                    λee.
                      λstop.
                        λest.
                          other_round
                            all
                            tab_size
                            ca
                            la
                            h
                            b
                            (next_expand
                              (expand_byte False tab_size (rep tab_size (add ca h) la) b))
            }
    }

theorem round_single
      (f : Classifiers)
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (b : UInt8)
      (one : Equal Nat (stop_distance (expand_width tab_size) ca) (Suc Zero))
      (eligible_now : IsTrue (bool_or all la))
    : (sp : Bool)
      → Equal Bool (input_sp b) sp
      → (tab : Bool)
      → Equal Bool (is_tab b) tab
      → (eligible : Bool)
      → Equal Bool (bool_or all la) eligible
      → (stop : Bool)
      → Equal Bool
        (on_stop tab_size (column_after tab_size (rep tab_size (add ca (Suc Zero)) la) b))
        stop
      → round_ok all tab_size ca la
        (Suc Zero)
        b
        (unexpand_rule
          b
          (next_expand (expand_byte False tab_size (rep tab_size (add ca (Suc Zero)) la) b))
          (Suc Zero)
          True
          sp
          tab
          eligible
          True
          stop) =
  λsp.
    match sp {
      True ↦
        λes.
          λtab.
            λet.
              λeligible.
                match eligible {
                  True ↦
                    λee.
                      λstop.
                        match stop {
                          True ↦
                            λest.
                              single_convert_round
                                f
                                all
                                tab_size
                                ca
                                la
                                b
                                (next_expand
                                  (expand_byte
                                    False
                                    tab_size
                                    (rep tab_size (add ca (Suc Zero)) la)
                                    b))
                                es
                                one
                                (one_of_is_one
                                  (stop_distance (expand_width tab_size) (Suc ca))
                                  (stop_after_space
                                    f
                                    tab_size
                                    (add ca (Suc Zero))
                                    la
                                    b
                                    es
                                    True
                                    est));
                          False ↦
                            λest.
                              single_hold_round
                                f
                                all
                                tab_size
                                ca
                                la
                                b
                                (next_expand
                                  (expand_byte
                                    False
                                    tab_size
                                    (rep tab_size (add ca (Suc Zero)) la)
                                    b))
                                es
                                eligible_now
                                one
                        };
                  False ↦
                    λee. λstop. λest. absurd (true_not_false (bool_or all la) eligible_now ee)
                };
      False ↦
        λes.
          λtab.
            match tab {
              True ↦
                λet.
                  λeligible.
                    match eligible {
                      True ↦
                        λee.
                          λstop.
                            λest.
                              single_tab_round
                                f
                                all
                                tab_size
                                ca
                                la
                                b
                                (next_expand
                                  (expand_byte
                                    False
                                    tab_size
                                    (rep tab_size (add ca (Suc Zero)) la)
                                    b))
                                one;
                      False ↦
                        λee.
                          λstop. λest. absurd (true_not_false (bool_or all la) eligible_now ee)
                    };
              False ↦
                λet.
                  λeligible.
                    λee.
                      λstop.
                        λest.
                          other_round
                            all
                            tab_size
                            ca
                            la
                            (Suc Zero)
                            b
                            (next_expand
                              (expand_byte
                                False
                                tab_size
                                (rep tab_size (add ca (Suc Zero)) la)
                                b))
            }
    }

theorem one_case
      (f : Classifiers)
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (b : UInt8)
      (eligible_now : IsTrue (bool_or all la))
    : (single : Bool)
      → Equal Bool (is_one (stop_distance (expand_width tab_size) ca)) single
      → round_ok all tab_size ca la
        (Suc Zero)
        b
        (unexpand_rule
          b
          (next_expand (expand_byte False tab_size (rep tab_size (add ca (Suc Zero)) la) b))
          (Suc Zero)
          True
          (input_sp b)
          (is_tab b)
          (bool_or all la)
          single
          (expand_on_stop
            (next_expand
              (expand_byte False tab_size (rep tab_size (add ca (Suc Zero)) la) b)))) =
  λsingle.
    match single {
      True ↦
        λis_single.
          round_single
            f
            all
            tab_size
            ca
            la
            b
            (one_of_is_one (stop_distance (expand_width tab_size) ca) is_single)
            eligible_now
            (input_sp b)
            Refl
            (is_tab b)
            Refl
            (bool_or all la)
            Refl
            (expand_on_stop
              (next_expand
                (expand_byte False tab_size (rep tab_size (add ca (Suc Zero)) la) b)))
            (after_bridge
              tab_size
              (rep tab_size (add ca (Suc Zero)) la)
              b
              (rep_coherent f tab_size (add ca (Suc Zero)) la));
      False ↦
        λnot_single.
          round_open
            f
            all
            tab_size
            ca
            la
            b
            (Suc Zero)
            True
            (one_lt
              (stop_distance (expand_width tab_size) ca)
              (spacing_distance_positive tab_size ca)
              not_single)
            (and_true_r (bool_or all la) eligible_now)
            (input_sp b)
            Refl
            (is_tab b)
            Refl
            (bool_or all la)
            Refl
            (expand_on_stop
              (next_expand
                (expand_byte False tab_size (rep tab_size (add ca (Suc Zero)) la) b)))
            (after_bridge
              tab_size
              (rep tab_size (add ca (Suc Zero)) la)
              b
              (rep_coherent f tab_size (add ca (Suc Zero)) la))
    }

theorem more_case
      (f : Classifiers) (all : Bool) (tab_size : Nat) (ca : Nat) (la : Bool) (b : UInt8)
    : (k : Nat)
      → IsTrue (held_fits tab_size all ca la (Suc k) True)
      → round_ok all tab_size ca la
        (Suc k)
        b
        (unexpand_byte all tab_size (canonical tab_size ca la (Suc k) True) b) =
  λk.
    match k {
      Zero ↦
        λfits.
          one_case
            f
            all
            tab_size
            ca
            la
            b
            (and_left (bool_or all la) True fits)
            (expand_on_stop (rep tab_size (add ca (Suc Zero)) la))
            (sym
              Bool
              (expand_on_stop (rep tab_size (add ca (Suc Zero)) la))
              (is_one (stop_distance (expand_width tab_size) ca))
              (stop_bridge
                tab_size
                (rep tab_size (add ca (Suc Zero)) la)
                (rep_coherent f tab_size (add ca (Suc Zero)) la)));
      Suc j ↦
        λfits.
          round_open
            f
            all
            tab_size
            ca
            la
            b
            (Suc (Suc j))
            True
            (and_right
              (bool_or all la)
              (lt_nat (Suc (Suc j)) (stop_distance (expand_width tab_size) ca))
              fits)
            fits
            (input_sp b)
            Refl
            (is_tab b)
            Refl
            (bool_or all la)
            Refl
            (expand_on_stop
              (next_expand
                (expand_byte False tab_size (rep tab_size (add ca (Suc (Suc j))) la) b)))
            (after_bridge
              tab_size
              (rep tab_size (add ca (Suc (Suc j))) la)
              b
              (rep_coherent f tab_size (add ca (Suc (Suc j))) la))
    }

theorem byte_round
      (f : Classifiers)
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (b : UInt8)
      (p : Bool)
    : (h : Nat)
      → IsTrue (held_fits tab_size all ca la h p)
      → round_ok all tab_size ca la h b
        (unexpand_byte all tab_size (canonical tab_size ca la h p) b) =
  λh.
    match h {
      Zero ↦
        λfits.
          round_open
            f
            all
            tab_size
            ca
            la
            b
            Zero
            p
            (spacing_distance_positive tab_size ca)
            fits
            (input_sp b)
            Refl
            (is_tab b)
            Refl
            (bool_or all la)
            Refl
            (expand_on_stop
              (next_expand (expand_byte False tab_size (rep tab_size (add ca Zero) la) b)))
            (after_bridge
              tab_size
              (rep tab_size (add ca Zero) la)
              b
              (rep_coherent f tab_size (add ca Zero) la));
      Suc k ↦
        match p {
          False ↦ λfits. absurd fits;
          True ↦ λfits. more_case f all tab_size ca la b k fits
        }
    }

fn flushed (step : UnexpandStep) : List UInt8 =
  match step {
    MkUnexpandStep emitted s ↦ list_append UInt8 emitted (unexpand_finish s)
  }

theorem glue_flushed
      (e1 : List UInt8) (step : UnexpandStep)
    : Equal
        (List UInt8)
        (flushed (unexpand_glue e1 step))
        (list_append UInt8 e1 (flushed step)) =
  match step {
    MkUnexpandStep e2 s2 ↦ (proof assoc for list_append) UInt8 e1 e2 (unexpand_finish s2)
  }

theorem flushed_from
      (all : Bool) (tab_size : Nat) (rest : List UInt8) (step : UnexpandStep)
    : Equal
        (List UInt8)
        (flushed (unexpand_from all tab_size rest step))
        (list_append
          UInt8
          (unexpand_emissions step)
          (flushed (unexpand_step all tab_size (unexpand_state step) rest))) =
  match step {
    MkUnexpandStep e1 s1 ↦ glue_flushed e1 (unexpand_step all tab_size s1 rest)
  }

theorem ustate_eta
      (s : UnexpandState)
    : Equal UnexpandState s (MkUnexpandState (state_column s) (state_held s) (state_prev s)) =
  match s {
    MkUnexpandState e h p ↦ Refl
  }

theorem estate_eta
      (f : Classifiers) (tab_size : Nat) (e : ExpandState) (valid : coherent tab_size e)
    : Equal ExpandState e (rep tab_size (expand_column e) (expand_leading e)) =
  state_ext
    tab_size
    e
    (rep tab_size (expand_column e) (expand_leading e))
    valid
    (rep_coherent f tab_size (expand_column e) (expand_leading e))
    Refl
    Refl

theorem joined_next
      (tab_size : Nat) (a : ExpandState) (u : List UInt8) (v : List UInt8)
    : Equal ExpandState
        (next_expand (expand_step False tab_size a (list_append UInt8 u v)))
        (next_expand
          (expand_step False tab_size (next_expand (expand_step False tab_size a u)) v)) =
  trans
    ExpandState
    (next_expand (expand_step False tab_size a (list_append UInt8 u v)))
    (next_expand (expand_from tab_size v (expand_step False tab_size a u)))
    (next_expand (expand_step False tab_size (next_expand (expand_step False tab_size a u)) v))
    (cong
      ExpandStep
      ExpandState
      (expand_step False tab_size a (list_append UInt8 u v))
      (expand_from tab_size v (expand_step False tab_size a u))
      next_expand
      (chunked_expand tab_size a u v))
    (expand_from_next tab_size v (expand_step False tab_size a u))

theorem reached_state
      (f : Classifiers)
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (h : Nat)
      (p : Bool)
      (b : UInt8)
      (round : Equal
        ExpandStep
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append
            UInt8
            (unexpand_emissions (unexpand_byte all tab_size (canonical tab_size ca la h p) b))
            (held_spaces
              (state_held
                (unexpand_state
                  (unexpand_byte all tab_size (canonical tab_size ca la h p) b))))))
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))))
    : Equal UnexpandState
        (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b))
        (canonical
          tab_size
          (expand_column
            (anchor_after
              tab_size
              ca
              la
              (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))
          (expand_leading
            (anchor_after
              tab_size
              ca
              la
              (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))
          (state_held
            (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))
          (state_prev
            (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))) =
  trans
    UnexpandState
    (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b))
    (MkUnexpandState
      (state_column
        (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))
      (state_held
        (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))
      (state_prev
        (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b))))
    (canonical
      tab_size
      (expand_column
        (anchor_after
          tab_size
          ca
          la
          (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))
      (expand_leading
        (anchor_after
          tab_size
          ca
          la
          (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))
      (state_held
        (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))
      (state_prev
        (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b))))
    (ustate_eta (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))
    (cong
      ExpandState
      UnexpandState
      (state_column
        (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))
      (rep
        tab_size
        (add
          (expand_column
            (anchor_after
              tab_size
              ca
              la
              (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))
          (state_held
            (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b))))
        (expand_leading
          (anchor_after
            tab_size
            ca
            la
            (unexpand_byte all tab_size (canonical tab_size ca la h p) b))))
      (λe.
        MkUnexpandState
          e
          (state_held
            (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))
          (state_prev
            (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b))))
      (trans
        ExpandState
        (state_column
          (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))
        (next_expand (expand_byte False tab_size (rep tab_size (add ca h) la) b))
        (rep
          tab_size
          (add
            (expand_column
              (anchor_after
                tab_size
                ca
                la
                (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))
            (state_held
              (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b))))
          (expand_leading
            (anchor_after
              tab_size
              ca
              la
              (unexpand_byte all tab_size (canonical tab_size ca la h p) b))))
        (byte_column all tab_size (canonical tab_size ca la h p) b)
        (reached_column
          f
          tab_size
          ca
          la
          h
          b
          (unexpand_emissions (unexpand_byte all tab_size (canonical tab_size ca la h p) b))
          (state_held
            (unexpand_state (unexpand_byte all tab_size (canonical tab_size ca la h p) b)))
          round)))

theorem reached_column
      (f : Classifiers)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (h : Nat)
      (b : UInt8)
      (emitted : List UInt8)
      (held : Nat)
      (round : Equal
        ExpandStep
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append UInt8 emitted (held_spaces held)))
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))))
    : Equal ExpandState
        (next_expand (expand_byte False tab_size (rep tab_size (add ca h) la) b))
        (rep
          tab_size
          (add
            (expand_column
              (next_expand (expand_step False tab_size (rep tab_size ca la) emitted)))
            held)
          (expand_leading
            (next_expand (expand_step False tab_size (rep tab_size ca la) emitted)))) =
  trans
    ExpandState
    (next_expand (expand_byte False tab_size (rep tab_size (add ca h) la) b))
    (next_expand
      (expand_step
        False
        tab_size
        (rep tab_size ca la)
        (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))))
    (rep
      tab_size
      (add
        (expand_column (next_expand (expand_step False tab_size (rep tab_size ca la) emitted)))
        held)
      (expand_leading (next_expand (expand_step False tab_size (rep tab_size ca la) emitted))))
    (sym
      ExpandState
      (next_expand
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))))
      (next_expand (expand_byte False tab_size (rep tab_size (add ca h) la) b))
      (trans
        ExpandState
        (next_expand
          (expand_step
            False
            tab_size
            (rep tab_size ca la)
            (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))))
        (next_expand
          (expand_step
            False
            tab_size
            (next_expand (expand_step False tab_size (rep tab_size ca la) (held_spaces h)))
            (Cons UInt8 b (Nil UInt8))))
        (next_expand (expand_byte False tab_size (rep tab_size (add ca h) la) b))
        (joined_next tab_size (rep tab_size ca la) (held_spaces h) (Cons UInt8 b (Nil UInt8)))
        (trans
          ExpandState
          (next_expand
            (expand_step
              False
              tab_size
              (next_expand (expand_step False tab_size (rep tab_size ca la) (held_spaces h)))
              (Cons UInt8 b (Nil UInt8))))
          (next_expand
            (expand_step
              False
              tab_size
              (rep tab_size (add ca h) la)
              (Cons UInt8 b (Nil UInt8))))
          (next_expand (expand_byte False tab_size (rep tab_size (add ca h) la) b))
          (cong
            ExpandState
            ExpandState
            (next_expand (expand_step False tab_size (rep tab_size ca la) (held_spaces h)))
            (rep tab_size (add ca h) la)
            (λe. next_expand (expand_step False tab_size e (Cons UInt8 b (Nil UInt8))))
            (spaces_next f tab_size ca la h))
          (expand_from_next
            tab_size
            (Nil UInt8)
            (expand_byte False tab_size (rep tab_size (add ca h) la) b)))))
    (trans
      ExpandState
      (next_expand
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))))
      (next_expand
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append UInt8 emitted (held_spaces held))))
      (rep
        tab_size
        (add
          (expand_column
            (next_expand (expand_step False tab_size (rep tab_size ca la) emitted)))
          held)
        (expand_leading
          (next_expand (expand_step False tab_size (rep tab_size ca la) emitted))))
      (cong
        ExpandStep
        ExpandState
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8))))
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append UInt8 emitted (held_spaces held)))
        next_expand
        (sym
          ExpandStep
          (expand_step
            False
            tab_size
            (rep tab_size ca la)
            (list_append UInt8 emitted (held_spaces held)))
          (expand_step
            False
            tab_size
            (rep tab_size ca la)
            (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8))))
          round))
      (trans
        ExpandState
        (next_expand
          (expand_step
            False
            tab_size
            (rep tab_size ca la)
            (list_append UInt8 emitted (held_spaces held))))
        (next_expand
          (expand_step
            False
            tab_size
            (next_expand (expand_step False tab_size (rep tab_size ca la) emitted))
            (held_spaces held)))
        (rep
          tab_size
          (add
            (expand_column
              (next_expand (expand_step False tab_size (rep tab_size ca la) emitted)))
            held)
          (expand_leading
            (next_expand (expand_step False tab_size (rep tab_size ca la) emitted))))
        (joined_next tab_size (rep tab_size ca la) emitted (held_spaces held))
        (trans
          ExpandState
          (next_expand
            (expand_step
              False
              tab_size
              (next_expand (expand_step False tab_size (rep tab_size ca la) emitted))
              (held_spaces held)))
          (next_expand
            (expand_step
              False
              tab_size
              (rep
                tab_size
                (expand_column
                  (next_expand (expand_step False tab_size (rep tab_size ca la) emitted)))
                (expand_leading
                  (next_expand (expand_step False tab_size (rep tab_size ca la) emitted))))
              (held_spaces held)))
          (rep
            tab_size
            (add
              (expand_column
                (next_expand (expand_step False tab_size (rep tab_size ca la) emitted)))
              held)
            (expand_leading
              (next_expand (expand_step False tab_size (rep tab_size ca la) emitted))))
          (cong
            ExpandState
            ExpandState
            (next_expand (expand_step False tab_size (rep tab_size ca la) emitted))
            (rep
              tab_size
              (expand_column
                (next_expand (expand_step False tab_size (rep tab_size ca la) emitted)))
              (expand_leading
                (next_expand (expand_step False tab_size (rep tab_size ca la) emitted))))
            (λe. next_expand (expand_step False tab_size e (held_spaces held)))
            (estate_eta
              f
              tab_size
              (next_expand (expand_step False tab_size (rep tab_size ca la) emitted))
              (steps_coherent
                tab_size
                emitted
                (rep tab_size ca la)
                (rep_coherent f tab_size ca la))))
          (spaces_next
            f
            tab_size
            (expand_column
              (next_expand (expand_step False tab_size (rep tab_size ca la) emitted)))
            (expand_leading
              (next_expand (expand_step False tab_size (rep tab_size ca la) emitted)))
            held))))

theorem round_list
      (f : Classifiers) (all : Bool) (tab_size : Nat) (xs : List UInt8)
    : (ca : Nat)
      → (la : Bool)
      → (h : Nat)
      → (p : Bool)
      → IsTrue (held_fits tab_size all ca la h p)
      → Equal ExpandStep
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (flushed (unexpand_step all tab_size (canonical tab_size ca la h p) xs)))
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append UInt8 (held_spaces h) xs)) =
  match xs {
    Nil ↦
      λca.
        λla.
          λh.
            λp.
              λfits.
                cong
                  (List UInt8)
                  ExpandStep
                  (held_spaces h)
                  (list_append UInt8 (held_spaces h) (Nil UInt8))
                  (λx. expand_step False tab_size (rep tab_size ca la) x)
                  (sym
                    (List UInt8)
                    (list_append UInt8 (held_spaces h) (Nil UInt8))
                    (held_spaces h)
                    ((proof right_unit for list_append) UInt8 (held_spaces h)));
    Cons b rest ↦
      λca.
        λla.
          λh.
            λp.
              λfits.
                round_cons
                  f
                  all
                  tab_size
                  b
                  rest
                  ca
                  la
                  h
                  p
                  (round_list f all tab_size rest)
                  (byte_round f all tab_size ca la b p h fits)
  }

theorem round_cons
      (f : Classifiers)
      (all : Bool)
      (tab_size : Nat)
      (b : UInt8)
      (rest : List UInt8)
      (ca : Nat)
      (la : Bool)
      (h : Nat)
      (p : Bool)
      (ih : (ca1 : Nat)
        → (la1 : Bool)
        → (h1 : Nat)
        → (p1 : Bool)
        → IsTrue
        (held_fits tab_size all ca1 la1 h1 p1)
        → Equal
        ExpandStep
        (expand_step
          False
          tab_size
          (rep tab_size ca1 la1)
          (flushed (unexpand_step all tab_size (canonical tab_size ca1 la1 h1 p1) rest)))
        (expand_step
          False
          tab_size
          (rep tab_size ca1 la1)
          (list_append UInt8 (held_spaces h1) rest)))
      (step_ok : round_ok
        all
        tab_size
        ca
        la
        h
        b
        (unexpand_byte all tab_size (canonical tab_size ca la h p) b))
    : Equal ExpandStep
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (flushed
            (unexpand_step all tab_size (canonical tab_size ca la h p) (Cons UInt8 b rest))))
        (expand_step
          False
          tab_size
          (rep tab_size ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b rest))) =
  let
    a = rep tab_size ca la;
    step = unexpand_byte all tab_size (canonical tab_size ca la h p) b;
    emitted = unexpand_emissions step;
    after = unexpand_state step;
    held = state_held after;
    anchor = anchor_after tab_size ca la step
  in
    trans
      ExpandStep
      (expand_step False tab_size a (flushed (unexpand_from all tab_size rest step)))
      (expand_step
        False
        tab_size
        a
        (list_append UInt8 emitted (flushed (unexpand_step all tab_size after rest))))
      (expand_step False tab_size a (list_append UInt8 (held_spaces h) (Cons UInt8 b rest)))
      (cong
        (List UInt8)
        ExpandStep
        (flushed (unexpand_from all tab_size rest step))
        (list_append UInt8 emitted (flushed (unexpand_step all tab_size after rest)))
        (λx. expand_step False tab_size a x)
        (flushed_from all tab_size rest step))
      (trans
        ExpandStep
        (expand_step
          False
          tab_size
          a
          (list_append UInt8 emitted (flushed (unexpand_step all tab_size after rest))))
        (expand_step
          False
          tab_size
          a
          (list_append UInt8 emitted (list_append UInt8 (held_spaces held) rest)))
        (expand_step False tab_size a (list_append UInt8 (held_spaces h) (Cons UInt8 b rest)))
        (ext_prefix
          tab_size
          a
          emitted
          (flushed (unexpand_step all tab_size after rest))
          (list_append UInt8 (held_spaces held) rest)
          (rep tab_size (expand_column anchor) (expand_leading anchor))
          (estate_eta
            f
            tab_size
            anchor
            (steps_coherent
              tab_size
              emitted
              (rep tab_size ca la)
              (rep_coherent f tab_size ca la)))
          (J
            (λs _.
              Equal
                ExpandStep
                (expand_step
                  False
                  tab_size
                  (rep tab_size (expand_column anchor) (expand_leading anchor))
                  (flushed (unexpand_step all tab_size s rest)))
                (expand_step
                  False
                  tab_size
                  (rep tab_size (expand_column anchor) (expand_leading anchor))
                  (list_append UInt8 (held_spaces held) rest)))
            (ih
              (expand_column anchor)
              (expand_leading anchor)
              held
              (state_prev after)
              step_ok.1)
            (sym
              UnexpandState
              after
              (canonical
                tab_size
                (expand_column anchor)
                (expand_leading anchor)
                held
                (state_prev after))
              (reached_state f all tab_size ca la h p b step_ok.2))))
        (trans
          ExpandStep
          (expand_step
            False
            tab_size
            a
            (list_append UInt8 emitted (list_append UInt8 (held_spaces held) rest)))
          (expand_step
            False
            tab_size
            a
            (list_append UInt8 (list_append UInt8 emitted (held_spaces held)) rest))
          (expand_step False tab_size a (list_append UInt8 (held_spaces h) (Cons UInt8 b rest)))
          (cong
            (List UInt8)
            ExpandStep
            (list_append UInt8 emitted (list_append UInt8 (held_spaces held) rest))
            (list_append UInt8 (list_append UInt8 emitted (held_spaces held)) rest)
            (λx. expand_step False tab_size a x)
            (sym
              (List UInt8)
              (list_append UInt8 (list_append UInt8 emitted (held_spaces held)) rest)
              (list_append UInt8 emitted (list_append UInt8 (held_spaces held) rest))
              ((proof assoc for list_append) UInt8 emitted (held_spaces held) rest)))
          (trans
            ExpandStep
            (expand_step
              False
              tab_size
              a
              (list_append UInt8 (list_append UInt8 emitted (held_spaces held)) rest))
            (expand_step
              False
              tab_size
              a
              (list_append
                UInt8
                (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))
                rest))
            (expand_step
              False
              tab_size
              a
              (list_append UInt8 (held_spaces h) (Cons UInt8 b rest)))
            (ext_append
              tab_size
              a
              (list_append UInt8 emitted (held_spaces held))
              (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))
              rest
              step_ok.2)
            (cong
              (List UInt8)
              ExpandStep
              (list_append
                UInt8
                (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))
                rest)
              (list_append UInt8 (held_spaces h) (Cons UInt8 b rest))
              (λx. expand_step False tab_size a x)
              ((proof assoc for list_append)
                UInt8
                (held_spaces h)
                (Cons UInt8 b (Nil UInt8))
                rest)))))
```

### The held-count bound

The bound has no premises, so the proof cannot assume what
`Data.Text.Expand` does with an SP byte. `classify_move` splits on its LF, HT
and BS tests of `expand_sp`, and each case has an invariant that every byte
preserves and that bounds the count:

- **SP as LF or as HT.** Every SP lands on a stop, so at most one is held
  (`small_ok`).
- **SP as BS.** A run grows only while the column walks back across columns
  that are not stops, so it fits within the distance to the next stop
  (`back_ok`).
- **SP as an ordinary byte.** The held run and the distance from the current
  column to the next stop together fit within the spacing (`on_ok`).

`bounded_by` is the shared induction over a chunk.

```ken
data SpMove : Type where {
  MoveReset : IsTrue (is_newline expand_sp) → SpMove;
  MoveStop : IsTrue (bool_not (is_newline expand_sp)) → IsTrue (is_tab expand_sp) → SpMove;
  MoveBack :
    IsTrue (bool_not (is_newline expand_sp))
    → IsTrue (bool_not (is_tab expand_sp))
    → IsTrue (is_backspace expand_sp)
    → SpMove;
  MoveOn :
    IsTrue (bool_not (is_newline expand_sp))
    → IsTrue (bool_not (is_tab expand_sp))
    → IsTrue (bool_not (is_backspace expand_sp))
    → SpMove
}

theorem not_of_false (x : Bool) (e : Equal Bool x False) : IsTrue (bool_not x) =
  J (λw _. IsTrue (bool_not w)) Proved (sym Bool x False e)

fn classify_move
    : (newline : Bool)
      → Equal Bool (is_newline expand_sp) newline
      → (tab : Bool)
      → Equal Bool (is_tab expand_sp) tab
      → (backspace : Bool)
      → Equal Bool (is_backspace expand_sp) backspace
      → SpMove =
  λnewline.
    match newline {
      True ↦ λen. λtab. λet. λbackspace. λeb. MoveReset en;
      False ↦
        λen.
          λtab.
            match tab {
              True ↦ λet. λbackspace. λeb. MoveStop (not_of_false (is_newline expand_sp) en) et;
              False ↦
                λet.
                  λbackspace.
                    match backspace {
                      True ↦
                        λeb.
                          MoveBack
                            (not_of_false (is_newline expand_sp) en)
                            (not_of_false (is_tab expand_sp) et)
                            eb;
                      False ↦
                        λeb.
                          MoveOn
                            (not_of_false (is_newline expand_sp) en)
                            (not_of_false (is_tab expand_sp) et)
                            (not_of_false (is_backspace expand_sp) eb)
                    }
            }
    }

theorem newline_not_tab
      (b : UInt8) (newline : IsTrue (is_newline b))
    : IsTrue (bool_not (is_tab b)) =
  J
    (λx _. IsTrue (bool_not (eq_int x (9 : Int))))
    (int_apart (10 : Int) (9 : Int) (λe. absurd e) (eq_int (10 : Int) (9 : Int)) Proved)
    (sym Int (uint8_to_int b) (10 : Int) (int_eq_sound (uint8_to_int b) (10 : Int) newline))

theorem newline_not_backspace
      (b : UInt8) (newline : IsTrue (is_newline b))
    : IsTrue (bool_not (is_backspace b)) =
  J
    (λx _. IsTrue (bool_not (eq_int x (8 : Int))))
    (int_apart (10 : Int) (8 : Int) (λe. absurd e) (eq_int (10 : Int) (8 : Int)) Proved)
    (sym Int (uint8_to_int b) (10 : Int) (int_eq_sound (uint8_to_int b) (10 : Int) newline))

theorem one_le_spacing (tab_size : Nat) : IsTrue (leq_nat (Suc Zero) (expand_width tab_size)) =
  match tab_size {
    Zero ↦ Proved;
    Suc k ↦ Proved
  }

theorem or_false_right
      (x : Bool) (y : Bool)
    : IsTrue (bool_or x y) → Equal Bool y False → IsTrue x =
  match x {
    True ↦ λh. λno. Proved;
    False ↦ λh. λno. absurd (true_not_false y h no)
  }

theorem and_or_left
      (x : Bool) (y : Bool) (z : Bool)
    : IsTrue (bool_and x y) → IsTrue (bool_and x (bool_or y z)) =
  match x {
    True ↦ λh. or_left y z h;
    False ↦ λh. absurd h
  }

theorem left_cancel_one
      (g : Nat) (x : Nat) (sum : Equal Nat (add g x) (Suc g))
    : Equal Nat x (Suc Zero) =
  add_cancel_r
    x
    (Suc Zero)
    g
    (trans
      Nat
      (add x g)
      (add g x)
      (add (Suc Zero) g)
      ((proof comm for add) x g)
      (trans
        Nat
        (add g x)
        (Suc g)
        (add (Suc Zero) g)
        sum
        (sym
          Nat
          (add (Suc Zero) g)
          (Suc g)
          (trans
            Nat
            (add (Suc Zero) g)
            (Suc (add Zero g))
            (Suc g)
            ((proof suc_l for add) Zero g)
            (cong Nat Nat (add Zero g) g Suc ((proof zero_l for add) g))))))

theorem gap_stop
      (tab_size : Nat) (c : Nat)
    : (d : Nat)
      → Equal Nat (stop_distance (expand_width tab_size) c) d
      → IsTrue (lt_nat Zero d)
      → IsTrue (on_stop tab_size (add c d)) =
  λd.
    match d {
      Zero ↦ λgap. λpos. absurd pos;
      Suc g ↦
        λgap.
          λpos.
            J
              (λx _. IsTrue (is_one x))
              Proved
              (sym
                Nat
                (stop_distance (expand_width tab_size) (add c g))
                (Suc Zero)
                (left_cancel_one
                  g
                  (stop_distance (expand_width tab_size) (add c g))
                  (trans
                    Nat
                    (add g (stop_distance (expand_width tab_size) (add c g)))
                    (stop_distance (expand_width tab_size) c)
                    (Suc g)
                    (distance_run
                      (expand_width tab_size)
                      c
                      g
                      (J
                        (λx _. IsTrue (lt_nat g x))
                        ((proof self_suc for lt_nat) g)
                        (sym Nat (stop_distance (expand_width tab_size) c) (Suc g) gap)))
                    gap)))
    }

theorem stop_after_gap
      (tab_size : Nat) (c : Nat)
    : IsTrue (on_stop tab_size (add c (stop_distance (expand_width tab_size) c))) =
  gap_stop
    tab_size
    c
    (stop_distance (expand_width tab_size) c)
    Refl
    (spacing_distance_positive tab_size c)

theorem leq_drop_suc (x : Nat) : (y : Nat) → IsTrue (leq_nat (Suc x) y) → IsTrue (leq_nat x y) =
  λy.
    match y {
      Zero ↦ λh. absurd h;
      Suc y2 ↦
        match x {
          Zero ↦ λh. Proved;
          Suc x2 ↦ λh. leq_drop_suc x2 y2 h
        }
    }

theorem after_bound
      (m : Nat) (g : Nat)
    : IsTrue (leq_nat g (Suc m)) → IsTrue (leq_nat (distance_after (Suc m) g) (Suc m)) =
  match g {
    Zero ↦ λh. (proof refl for leq_nat) (Suc m);
    Suc g1 ↦
      match g1 {
        Zero ↦ λh. (proof refl for leq_nat) (Suc m);
        Suc g2 ↦ λh. leq_drop_suc (Suc g2) (Suc m) h
      }
  }

theorem distance_bound
      (m : Nat) (c : Nat)
    : IsTrue (leq_nat (stop_distance (Suc m) c) (Suc m)) =
  match c {
    Zero ↦ (proof refl for leq_nat) (Suc m);
    Suc c2 ↦ after_bound m (stop_distance (Suc m) c2) (distance_bound m c2)
  }

theorem spacing_distance_bound
      (tab_size : Nat) (c : Nat)
    : IsTrue (leq_nat (stop_distance (expand_width tab_size) c) (expand_width tab_size)) =
  match tab_size {
    Zero ↦ distance_bound Zero c;
    Suc k ↦ distance_bound k c
  }

theorem after_below
      (m : Nat) (g : Nat)
    : IsTrue (leq_nat g (Suc m))
      → IsTrue (lt_nat Zero g)
      → Equal Bool (is_one g) False
      → IsTrue (lt_nat (distance_after (Suc m) g) (Suc m)) =
  match g {
    Zero ↦ λbound. λpos. λopen. absurd pos;
    Suc g1 ↦
      match g1 {
        Zero ↦ λbound. λpos. λopen. absurd open;
        Suc g2 ↦ λbound. λpos. λopen. (proof from_leq_suc for lt_nat) g2 m bound
      }
  }

theorem not_stop_below
      (tab_size : Nat) (c : Nat)
    : Equal Bool (on_stop tab_size c) False
      → IsTrue (lt_nat (stop_distance (expand_width tab_size) c) (expand_width tab_size)) =
  match c {
    Zero ↦ λopen. absurd open;
    Suc c0 ↦
      match tab_size {
        Zero ↦
          λopen.
            after_below
              Zero
              (stop_distance (Suc Zero) c0)
              (distance_bound Zero c0)
              (stop_distance_positive Zero c0)
              open;
        Suc k ↦
          λopen.
            after_below
              k
              (stop_distance (Suc k) c0)
              (distance_bound k c0)
              (stop_distance_positive k c0)
              open
      }
  }

fn small_ok (s : UnexpandState) : Bool = leq_nat (state_held s) (Suc Zero)

fn on_fits (tab_size : Nat) (c : Nat) (h : Nat) : Bool =
  match h {
    Zero ↦ True;
    Suc k ↦
      match k {
        Zero ↦ True;
        Suc j ↦
          bool_and
            (bool_not (on_stop tab_size c))
            (leq_nat
              (add (Suc (Suc j)) (stop_distance (expand_width tab_size) c))
              (expand_width tab_size))
      }
  }

fn back_fits (tab_size : Nat) (c : Nat) (h : Nat) : Bool =
  match h {
    Zero ↦ True;
    Suc k ↦
      match k {
        Zero ↦ True;
        Suc j ↦
          bool_and
            (bool_not (on_stop tab_size c))
            (leq_nat (Suc (Suc j)) (stop_distance (expand_width tab_size) c))
      }
  }

fn on_ok (tab_size : Nat) (all : Bool) (s : UnexpandState) : Bool =
  match s {
    MkUnexpandState e h p ↦
      bool_and
        (leq_nat h (expand_width tab_size))
        (bool_or
          (on_fits tab_size (expand_column e) h)
          (bool_not (bool_or all (expand_leading e))))
  }

fn back_ok (tab_size : Nat) (all : Bool) (s : UnexpandState) : Bool =
  match s {
    MkUnexpandState e h p ↦
      bool_and
        (leq_nat h (expand_width tab_size))
        (bool_or
          (back_fits tab_size (expand_column e) h)
          (bool_not (bool_or all (expand_leading e))))
  }

theorem stop_at
      (tab_size : Nat)
      (e : ExpandState)
      (b : UInt8)
      (c2 : Nat)
      (stop : Bool)
      (reached : Equal Nat (column_after tab_size e b) c2)
      (at_stop : Equal Bool (on_stop tab_size (column_after tab_size e b)) stop)
    : Equal Bool (on_stop tab_size c2) stop =
  trans
    Bool
    (on_stop tab_size c2)
    (on_stop tab_size (column_after tab_size e b))
    stop
    (cong
      Nat
      Bool
      c2
      (column_after tab_size e b)
      (on_stop tab_size)
      (sym Nat (column_after tab_size e b) c2 reached))
    at_stop

theorem next_of
      (tab_size : Nat)
      (e : ExpandState)
      (b : UInt8)
      (emitted : List UInt8)
      (n2 : ExpandState)
      (step : Equal ExpandStep (expand_byte False tab_size e b) (MkExpandStep emitted n2))
    : Equal ExpandState (next_expand (expand_byte False tab_size e b)) n2 =
  cong
    ExpandStep
    ExpandState
    (expand_byte False tab_size e b)
    (MkExpandStep emitted n2)
    next_expand
    step

theorem small_rule
      (tab_size : Nat)
      (c : Nat)
      (t : Nat)
      (l : Bool)
      (b : UInt8)
      (h : Nat)
      (p : Bool)
      (stops : IsTrue
        (input_sp b)
        → IsTrue
        (on_stop tab_size (column_after tab_size (MkExpandState c t l) b)))
      (ok : IsTrue (leq_nat h (Suc Zero)))
    : (sp : Bool)
      → Equal Bool (input_sp b) sp
      → (tab : Bool)
      → (eligible : Bool)
      → (single : Bool)
      → (stop : Bool)
      → Equal Bool (on_stop tab_size (column_after tab_size (MkExpandState c t l) b)) stop
      → IsTrue
        (small_ok
          (unexpand_state
            (unexpand_rule
              b
              (next_expand (expand_byte False tab_size (MkExpandState c t l) b))
              h
              p
              sp
              tab
              eligible
              single
              stop))) =
  λsp.
    match sp {
      True ↦
        λes.
          λtab.
            λeligible.
              match eligible {
                True ↦
                  λsingle.
                    match single {
                      True ↦
                        λstop.
                          match stop {
                            True ↦ λest. Proved;
                            False ↦ λest. Proved
                          };
                      False ↦
                        λstop.
                          match stop {
                            True ↦
                              λest.
                                match p {
                                  True ↦ Proved;
                                  False ↦ Proved
                                };
                            False ↦
                              λest.
                                absurd
                                  (true_not_false
                                    (on_stop
                                      tab_size
                                      (column_after tab_size (MkExpandState c t l) b))
                                    (stops es)
                                    est)
                          }
                    };
                False ↦ λsingle. λstop. λest. ok
              };
      False ↦
        λes.
          λtab.
            match tab {
              True ↦
                λeligible.
                  match eligible {
                    True ↦
                      λsingle.
                        match single {
                          True ↦ λstop. λest. Proved;
                          False ↦ λstop. λest. Proved
                        };
                    False ↦ λsingle. λstop. λest. ok
                  };
              False ↦ λeligible. λsingle. λstop. λest. Proved
            }
    }

theorem on_grow
      (tab_size : Nat) (c : Nat)
    : (h : Nat)
      → IsTrue (on_fits tab_size c h)
      → Equal Bool (held_at tab_size c h) False
      → Equal Bool (is_one (stop_distance (expand_width tab_size) c)) False
      → IsTrue
        (bool_and
          (leq_nat (Suc h) (expand_width tab_size))
          (on_fits tab_size (Suc c) (Suc h))) =
  λh.
    match h {
      Zero ↦
        λfits.
          λnot_single.
            λopen.
              and_true_r (leq_nat (Suc Zero) (expand_width tab_size)) (one_le_spacing tab_size);
      Suc k ↦
        match k {
          Zero ↦
            λfits.
              λnot_single.
                λopen.
                  on_two
                    tab_size
                    c
                    (on_shift_le
                      (expand_width tab_size)
                      (Suc Zero)
                      (stop_distance (expand_width tab_size) c)
                      (expand_width tab_size)
                      open
                      (spacing_distance_positive tab_size c)
                      (suc_below
                        (stop_distance (expand_width tab_size) c)
                        (expand_width tab_size)
                        (not_stop_below tab_size c not_single)))
                    open;
          Suc j ↦
            λfits.
              λnot_single.
                λopen.
                  on_more
                    tab_size
                    c
                    (Suc (Suc j))
                    (on_shift_le
                      (expand_width tab_size)
                      (Suc (Suc j))
                      (stop_distance (expand_width tab_size) c)
                      (expand_width tab_size)
                      open
                      (spacing_distance_positive tab_size c)
                      (and_right
                        (bool_not (on_stop tab_size c))
                        (leq_nat
                          (add (Suc (Suc j)) (stop_distance (expand_width tab_size) c))
                          (expand_width tab_size))
                        fits))
                    open
        }
    }

theorem suc_below
      (x : Nat) (n : Nat) (below : IsTrue (lt_nat x n))
    : IsTrue (leq_nat (add (Suc Zero) x) n) =
  J
    (λy _. IsTrue (leq_nat y n))
    ((proof to_leq_suc for lt_nat) x n below)
    (sym
      Nat
      (add (Suc Zero) x)
      (Suc x)
      (trans
        Nat
        (add (Suc Zero) x)
        (Suc (add Zero x))
        (Suc x)
        ((proof suc_l for add) Zero x)
        (cong Nat Nat (add Zero x) x Suc ((proof zero_l for add) x))))

theorem on_shift_le
      (n : Nat)
      (h : Nat)
      (g : Nat)
      (bound : Nat)
      (open : Equal Bool (is_one g) False)
      (pos : IsTrue (lt_nat Zero g))
      (le : IsTrue (leq_nat (add h g) bound))
    : IsTrue (leq_nat (add (Suc h) (distance_after n g)) bound) =
  J
    (λy _. IsTrue (leq_nat y bound))
    le
    (sym Nat (add (Suc h) (distance_after n g)) (add h g) (on_shift n h g open pos))

theorem on_shift
      (n : Nat) (h : Nat) (g : Nat)
    : Equal Bool (is_one g) False
      → IsTrue (lt_nat Zero g)
      → Equal Nat (add (Suc h) (distance_after n g)) (add h g) =
  match g {
    Zero ↦ λopen. λpos. absurd pos;
    Suc g1 ↦
      match g1 {
        Zero ↦ λopen. λpos. absurd open;
        Suc g2 ↦
          λopen.
            λpos.
              cong Nat Nat (add (Suc h) g2) (Suc (add h g2)) Suc ((proof suc_l for add) h g2)
      }
  }

theorem on_two
      (tab_size : Nat)
      (c : Nat)
      (le : IsTrue
        (leq_nat
          (add (Suc (Suc Zero)) (stop_distance (expand_width tab_size) (Suc c)))
          (expand_width tab_size)))
      (open : Equal Bool (is_one (stop_distance (expand_width tab_size) c)) False)
    : IsTrue
        (bool_and
          (leq_nat (Suc (Suc Zero)) (expand_width tab_size))
          (on_fits tab_size (Suc c) (Suc (Suc Zero)))) =
  on_more tab_size c (Suc Zero) le open

theorem on_more
      (tab_size : Nat)
      (c : Nat)
      (h : Nat)
      (le : IsTrue
        (leq_nat
          (add (Suc h) (stop_distance (expand_width tab_size) (Suc c)))
          (expand_width tab_size)))
      (open : Equal Bool (is_one (stop_distance (expand_width tab_size) c)) False)
    : IsTrue
        (bool_and
          (leq_nat (Suc h) (expand_width tab_size))
          (on_fits tab_size (Suc c) (Suc h))) =
  and_true
    (leq_nat (Suc h) (expand_width tab_size))
    (on_fits tab_size (Suc c) (Suc h))
    ((proof trans for leq_nat)
      (Suc h)
      (add (Suc h) (stop_distance (expand_width tab_size) (Suc c)))
      (expand_width tab_size)
      (leq_nat_add_left_bound (Suc h) (stop_distance (expand_width tab_size) (Suc c)))
      le)
    (on_fits_more tab_size c h le open)

theorem on_fits_more
      (tab_size : Nat) (c : Nat)
    : (h : Nat)
      → IsTrue
        (leq_nat
          (add (Suc h) (stop_distance (expand_width tab_size) (Suc c)))
          (expand_width tab_size))
      → Equal Bool (is_one (stop_distance (expand_width tab_size) c)) False
      → IsTrue (on_fits tab_size (Suc c) (Suc h)) =
  λh.
    match h {
      Zero ↦ λle. λopen. Proved;
      Suc j ↦
        λle.
          λopen.
            and_true
              (bool_not (on_stop tab_size (Suc c)))
              (leq_nat
                (add (Suc (Suc j)) (stop_distance (expand_width tab_size) (Suc c)))
                (expand_width tab_size))
              (not_of_false (is_one (stop_distance (expand_width tab_size) c)) open)
              le
    }

theorem false_of_not (x : Bool) : IsTrue (bool_not x) → Equal Bool x False =
  match x {
    True ↦ λh. absurd h;
    False ↦ λh. Proved
  }

theorem inel_and
      (all : Bool) (l : Bool) (x : Bool)
    : Equal Bool (bool_or all l) False → IsTrue (bool_not (bool_or all (bool_and l x))) =
  match all {
    True ↦ λe. absurd e;
    False ↦
      match l {
        True ↦ λe. absurd e;
        False ↦ λe. Proved
      }
  }

theorem inel_false
      (all : Bool) (l : Bool)
    : Equal Bool (bool_or all l) False → IsTrue (bool_not (bool_or all False)) =
  match all {
    True ↦ λe. absurd e;
    False ↦ λe. Proved
  }

theorem fits_when_eligible
      (fits : Bool)
      (all : Bool)
      (l : Bool)
      (bound : Bool)
      (ok : IsTrue (bool_and bound (bool_or fits (bool_not (bool_or all l)))))
      (eligible : Equal Bool (bool_or all l) True)
    : IsTrue fits =
  or_false_right
    fits
    (bool_not (bool_or all l))
    (and_right bound (bool_or fits (bool_not (bool_or all l))) ok)
    (cong Bool Bool (bool_or all l) True bool_not eligible)

theorem on_rule
      (all : Bool)
      (tab_size : Nat)
      (c : Nat)
      (t : Nat)
      (l : Bool)
      (b : UInt8)
      (h : Nat)
      (p : Bool)
      (on_step : IsTrue
        (input_sp b)
        → (moved : Equal Nat (column_after tab_size (MkExpandState c t l) b) (Suc c))
        × Equal Bool
          (expand_leading (next_expand (expand_byte False tab_size (MkExpandState c t l) b)))
          (bool_and l (is_blank b)))
      (valid : coherent tab_size (MkExpandState c t l))
      (ok : IsTrue (on_ok tab_size all (MkUnexpandState (MkExpandState c t l) h p)))
    : (sp : Bool)
      → Equal Bool (input_sp b) sp
      → (tab : Bool)
      → Equal Bool (is_tab b) tab
      → (eligible : Bool)
      → Equal Bool (bool_or all l) eligible
      → (single : Bool)
      → Equal Bool (held_at tab_size c h) single
      → (stop : Bool)
      → Equal Bool (on_stop tab_size (column_after tab_size (MkExpandState c t l) b)) stop
      → IsTrue
        (on_ok
          tab_size
          all
          (unexpand_state
            (unexpand_rule
              b
              (next_expand (expand_byte False tab_size (MkExpandState c t l) b))
              h
              p
              sp
              tab
              eligible
              single
              stop))) =
  λsp.
    match sp {
      True ↦
        λes.
          λtab.
            λet.
              λeligible.
                match eligible {
                  True ↦
                    λee.
                      λsingle.
                        match single {
                          True ↦
                            λesg.
                              λstop.
                                match stop {
                                  True ↦ λest. Proved;
                                  False ↦
                                    λest.
                                      and_true_r
                                        (leq_nat (Suc Zero) (expand_width tab_size))
                                        (one_le_spacing tab_size)
                                };
                          False ↦
                            λesg.
                              λstop.
                                match stop {
                                  True ↦
                                    λest.
                                      match p {
                                        True ↦ Proved;
                                        False ↦
                                          and_true_r
                                            (leq_nat (Suc Zero) (expand_width tab_size))
                                            (one_le_spacing tab_size)
                                      };
                                  False ↦
                                    λest.
                                      on_ok_move
                                        tab_size
                                        all
                                        (next_expand
                                          (expand_byte False tab_size (MkExpandState c t l) b))
                                        (Suc h)
                                        True
                                        (Suc c)
                                        (bool_and l (is_blank b))
                                        (on_step es).1
                                        (on_step es).2
                                        (and_or_left
                                          (leq_nat (Suc h) (expand_width tab_size))
                                          (on_fits tab_size (Suc c) (Suc h))
                                          (bool_not (bool_or all (bool_and l (is_blank b))))
                                          (on_grow
                                            tab_size
                                            c
                                            h
                                            (fits_when_eligible
                                              (on_fits tab_size c h)
                                              all
                                              l
                                              (leq_nat h (expand_width tab_size))
                                              ok
                                              ee)
                                            esg
                                            (stop_at
                                              tab_size
                                              (MkExpandState c t l)
                                              b
                                              (Suc c)
                                              False
                                              (on_step es).1
                                              est)))
                                }
                        };
                  False ↦
                    λee.
                      λsingle.
                        λesg.
                          λstop.
                            λest.
                              on_ok_move
                                tab_size
                                all
                                (next_expand
                                  (expand_byte False tab_size (MkExpandState c t l) b))
                                h
                                True
                                (Suc c)
                                (bool_and l (is_blank b))
                                (on_step es).1
                                (on_step es).2
                                (and_true
                                  (leq_nat h (expand_width tab_size))
                                  (bool_or
                                    (on_fits tab_size (Suc c) h)
                                    (bool_not (bool_or all (bool_and l (is_blank b)))))
                                  (and_left
                                    (leq_nat h (expand_width tab_size))
                                    (bool_or (on_fits tab_size c h) (bool_not (bool_or all l)))
                                    ok)
                                  (or_right
                                    (on_fits tab_size (Suc c) h)
                                    (bool_not (bool_or all (bool_and l (is_blank b))))
                                    (inel_and all l (is_blank b) ee)))
                };
      False ↦
        λes.
          λtab.
            match tab {
              True ↦
                λet.
                  λeligible.
                    match eligible {
                      True ↦
                        λee.
                          λsingle.
                            match single {
                              True ↦ λesg. λstop. λest. Proved;
                              False ↦ λesg. λstop. λest. Proved
                            };
                      False ↦
                        λee.
                          λsingle.
                            λesg.
                              λstop.
                                λest.
                                  J
                                    (λx _.
                                      IsTrue (on_ok tab_size all (MkUnexpandState x h True)))
                                    (tab_copy_ok
                                      tab_size
                                      all
                                      c
                                      l
                                      b
                                      h
                                      (on_fits tab_size c h)
                                      (on_fits
                                        tab_size
                                        (add c (stop_distance (expand_width tab_size) c))
                                        h)
                                      et
                                      ok
                                      ee)
                                    (sym
                                      ExpandState
                                      (next_expand
                                        (expand_byte False tab_size (MkExpandState c t l) b))
                                      (MkExpandState
                                        (add c (stop_distance (expand_width tab_size) c))
                                        Zero
                                        l)
                                      (next_of
                                        tab_size
                                        (MkExpandState c t l)
                                        b
                                        (held_spaces (stop_distance (expand_width tab_size) c))
                                        (MkExpandState
                                          (add c (stop_distance (expand_width tab_size) c))
                                          Zero
                                          l)
                                        (ht_step
                                          tab_size
                                          c
                                          t
                                          l
                                          b
                                          et
                                          (tab_not_newline b et)
                                          (tab_not_backspace b et)
                                          valid)))
                    };
              False ↦ λet. λeligible. λee. λsingle. λesg. λstop. λest. Proved
            }
    }

theorem tab_copy_ok
      (tab_size : Nat)
      (all : Bool)
      (c : Nat)
      (l : Bool)
      (b : UInt8)
      (h : Nat)
      (fits_before : Bool)
      (fits_after : Bool)
      (tab : IsTrue (is_tab b))
      (ok : IsTrue
        (bool_and
          (leq_nat h (expand_width tab_size))
          (bool_or fits_before (bool_not (bool_or all l)))))
      (ineligible : Equal Bool (bool_or all l) False)
    : IsTrue
        (bool_and
          (leq_nat h (expand_width tab_size))
          (bool_or fits_after (bool_not (bool_or all l)))) =
  and_true
    (leq_nat h (expand_width tab_size))
    (bool_or fits_after (bool_not (bool_or all l)))
    (and_left
      (leq_nat h (expand_width tab_size))
      (bool_or fits_before (bool_not (bool_or all l)))
      ok)
    (or_right fits_after (bool_not (bool_or all l)) (not_of_false (bool_or all l) ineligible))

theorem two_le
      (g : Nat)
    : IsTrue (lt_nat Zero g)
      → Equal Bool (is_one g) False
      → IsTrue (leq_nat (Suc (Suc Zero)) g) =
  match g {
    Zero ↦ λpos. λopen. absurd pos;
    Suc g1 ↦
      match g1 {
        Zero ↦ λpos. λopen. absurd open;
        Suc g2 ↦ λpos. λopen. Proved
      }
  }

theorem after_back
      (n : Nat) (g : Nat)
    : IsTrue (lt_nat Zero g)
      → Equal Bool (is_one g) False
      → Equal Nat g (Suc (distance_after n g)) =
  match g {
    Zero ↦ λpos. λopen. absurd pos;
    Suc g1 ↦
      match g1 {
        Zero ↦ λpos. λopen. absurd open;
        Suc g2 ↦ λpos. λopen. Refl
      }
  }

theorem back_up
      (tab_size : Nat)
      (y : Nat)
      (j : Nat)
      (le : IsTrue (leq_nat (Suc (Suc j)) (stop_distance (expand_width tab_size) y)))
      (open : Equal Bool (on_stop tab_size y) False)
    : IsTrue
        (bool_and
          (leq_nat (Suc (Suc j)) (expand_width tab_size))
          (back_fits tab_size y (Suc (Suc j)))) =
  and_true
    (leq_nat (Suc (Suc j)) (expand_width tab_size))
    (back_fits tab_size y (Suc (Suc j)))
    ((proof trans for leq_nat)
      (Suc (Suc j))
      (stop_distance (expand_width tab_size) y)
      (expand_width tab_size)
      le
      (spacing_distance_bound tab_size y))
    (and_true
      (bool_not (on_stop tab_size y))
      (leq_nat (Suc (Suc j)) (stop_distance (expand_width tab_size) y))
      (not_of_false (on_stop tab_size y) open)
      le)

theorem back_two
      (tab_size : Nat)
    : (c : Nat)
      → Equal Bool (held_at tab_size c (Suc Zero)) False
      → Equal Bool (on_stop tab_size (sub c (Suc Zero))) False
      → IsTrue
        (bool_and
          (leq_nat (Suc (Suc Zero)) (expand_width tab_size))
          (back_fits tab_size (sub c (Suc Zero)) (Suc (Suc Zero)))) =
  λc.
    match c {
      Zero ↦ λnot_single. λopen. absurd not_single;
      Suc y ↦
        λnot_single.
          λopen.
            back_up
              tab_size
              y
              Zero
              (two_le
                (stop_distance (expand_width tab_size) y)
                (spacing_distance_positive tab_size y)
                not_single)
              open
    }

theorem back_more
      (tab_size : Nat) (j : Nat)
    : (c : Nat)
      → IsTrue (back_fits tab_size c (Suc (Suc j)))
      → Equal Bool (on_stop tab_size (sub c (Suc Zero))) False
      → IsTrue
        (bool_and
          (leq_nat (Suc (Suc (Suc j))) (expand_width tab_size))
          (back_fits tab_size (sub c (Suc Zero)) (Suc (Suc (Suc j))))) =
  λc.
    match c {
      Zero ↦
        λfits.
          λopen.
            absurd
              (and_left
                (bool_not (on_stop tab_size Zero))
                (leq_nat (Suc (Suc j)) (stop_distance (expand_width tab_size) Zero))
                fits);
      Suc y ↦
        λfits.
          λopen.
            back_up
              tab_size
              y
              (Suc j)
              (J
                (λx _. IsTrue (leq_nat (Suc (Suc (Suc j))) x))
                (and_right
                  (bool_not (on_stop tab_size (Suc y)))
                  (leq_nat (Suc (Suc j)) (stop_distance (expand_width tab_size) (Suc y)))
                  fits)
                (sym
                  Nat
                  (stop_distance (expand_width tab_size) y)
                  (Suc
                    (distance_after
                      (expand_width tab_size)
                      (stop_distance (expand_width tab_size) y)))
                  (after_back
                    (expand_width tab_size)
                    (stop_distance (expand_width tab_size) y)
                    (spacing_distance_positive tab_size y)
                    (false_of_not
                      (is_one (stop_distance (expand_width tab_size) y))
                      (and_left
                        (bool_not (on_stop tab_size (Suc y)))
                        (leq_nat (Suc (Suc j)) (stop_distance (expand_width tab_size) (Suc y)))
                        fits)))))
              open
    }

theorem back_grow
      (tab_size : Nat) (c : Nat)
    : (h : Nat)
      → IsTrue (back_fits tab_size c h)
      → Equal Bool (held_at tab_size c h) False
      → Equal Bool (on_stop tab_size (sub c (Suc Zero))) False
      → IsTrue
        (bool_and
          (leq_nat (Suc h) (expand_width tab_size))
          (back_fits tab_size (sub c (Suc Zero)) (Suc h))) =
  λh.
    match h {
      Zero ↦
        λfits.
          λnot_single.
            λopen.
              and_true_r (leq_nat (Suc Zero) (expand_width tab_size)) (one_le_spacing tab_size);
      Suc k ↦
        match k {
          Zero ↦ λfits. λnot_single. λopen. back_two tab_size c not_single open;
          Suc j ↦ λfits. λnot_single. λopen. back_more tab_size j c fits open
        }
    }

theorem back_rule
      (all : Bool)
      (tab_size : Nat)
      (c : Nat)
      (t : Nat)
      (l : Bool)
      (b : UInt8)
      (h : Nat)
      (p : Bool)
      (back_step : IsTrue
        (input_sp b)
        → (moved : Equal Nat (column_after tab_size (MkExpandState c t l) b) (sub c (Suc Zero)))
        × Equal Bool
          (expand_leading (next_expand (expand_byte False tab_size (MkExpandState c t l) b)))
          False)
      (valid : coherent tab_size (MkExpandState c t l))
      (ok : IsTrue (back_ok tab_size all (MkUnexpandState (MkExpandState c t l) h p)))
    : (sp : Bool)
      → Equal Bool (input_sp b) sp
      → (tab : Bool)
      → Equal Bool (is_tab b) tab
      → (eligible : Bool)
      → Equal Bool (bool_or all l) eligible
      → (single : Bool)
      → Equal Bool (held_at tab_size c h) single
      → (stop : Bool)
      → Equal Bool (on_stop tab_size (column_after tab_size (MkExpandState c t l) b)) stop
      → IsTrue
        (back_ok
          tab_size
          all
          (unexpand_state
            (unexpand_rule
              b
              (next_expand (expand_byte False tab_size (MkExpandState c t l) b))
              h
              p
              sp
              tab
              eligible
              single
              stop))) =
  λsp.
    match sp {
      True ↦
        λes.
          λtab.
            λet.
              λeligible.
                match eligible {
                  True ↦
                    λee.
                      λsingle.
                        match single {
                          True ↦
                            λesg.
                              λstop.
                                match stop {
                                  True ↦ λest. Proved;
                                  False ↦
                                    λest.
                                      and_true_r
                                        (leq_nat (Suc Zero) (expand_width tab_size))
                                        (one_le_spacing tab_size)
                                };
                          False ↦
                            λesg.
                              λstop.
                                match stop {
                                  True ↦
                                    λest.
                                      match p {
                                        True ↦ Proved;
                                        False ↦
                                          and_true_r
                                            (leq_nat (Suc Zero) (expand_width tab_size))
                                            (one_le_spacing tab_size)
                                      };
                                  False ↦
                                    λest.
                                      back_ok_move
                                        tab_size
                                        all
                                        (next_expand
                                          (expand_byte False tab_size (MkExpandState c t l) b))
                                        (Suc h)
                                        True
                                        (sub c (Suc Zero))
                                        False
                                        (back_step es).1
                                        (back_step es).2
                                        (and_or_left
                                          (leq_nat (Suc h) (expand_width tab_size))
                                          (back_fits tab_size (sub c (Suc Zero)) (Suc h))
                                          (bool_not (bool_or all False))
                                          (back_grow
                                            tab_size
                                            c
                                            h
                                            (fits_when_eligible
                                              (back_fits tab_size c h)
                                              all
                                              l
                                              (leq_nat h (expand_width tab_size))
                                              ok
                                              ee)
                                            esg
                                            (stop_at
                                              tab_size
                                              (MkExpandState c t l)
                                              b
                                              (sub c (Suc Zero))
                                              False
                                              (back_step es).1
                                              est)))
                                }
                        };
                  False ↦
                    λee.
                      λsingle.
                        λesg.
                          λstop.
                            λest.
                              back_ok_move
                                tab_size
                                all
                                (next_expand
                                  (expand_byte False tab_size (MkExpandState c t l) b))
                                h
                                True
                                (sub c (Suc Zero))
                                False
                                (back_step es).1
                                (back_step es).2
                                (and_true
                                  (leq_nat h (expand_width tab_size))
                                  (bool_or
                                    (back_fits tab_size (sub c (Suc Zero)) h)
                                    (bool_not (bool_or all False)))
                                  (and_left
                                    (leq_nat h (expand_width tab_size))
                                    (bool_or
                                      (back_fits tab_size c h)
                                      (bool_not (bool_or all l)))
                                    ok)
                                  (or_right
                                    (back_fits tab_size (sub c (Suc Zero)) h)
                                    (bool_not (bool_or all False))
                                    (inel_false all l ee)))
                };
      False ↦
        λes.
          λtab.
            match tab {
              True ↦
                λet.
                  λeligible.
                    match eligible {
                      True ↦
                        λee.
                          λsingle.
                            match single {
                              True ↦ λesg. λstop. λest. Proved;
                              False ↦ λesg. λstop. λest. Proved
                            };
                      False ↦
                        λee.
                          λsingle.
                            λesg.
                              λstop.
                                λest.
                                  J
                                    (λx _.
                                      IsTrue (back_ok tab_size all (MkUnexpandState x h True)))
                                    (tab_copy_ok
                                      tab_size
                                      all
                                      c
                                      l
                                      b
                                      h
                                      (back_fits tab_size c h)
                                      (back_fits
                                        tab_size
                                        (add c (stop_distance (expand_width tab_size) c))
                                        h)
                                      et
                                      ok
                                      ee)
                                    (sym
                                      ExpandState
                                      (next_expand
                                        (expand_byte False tab_size (MkExpandState c t l) b))
                                      (MkExpandState
                                        (add c (stop_distance (expand_width tab_size) c))
                                        Zero
                                        l)
                                      (next_of
                                        tab_size
                                        (MkExpandState c t l)
                                        b
                                        (held_spaces (stop_distance (expand_width tab_size) c))
                                        (MkExpandState
                                          (add c (stop_distance (expand_width tab_size) c))
                                          Zero
                                          l)
                                        (ht_step
                                          tab_size
                                          c
                                          t
                                          l
                                          b
                                          et
                                          (tab_not_newline b et)
                                          (tab_not_backspace b et)
                                          valid)))
                    };
              False ↦ λet. λeligible. λee. λsingle. λesg. λstop. λest. Proved
            }
    }

theorem reset_stops
      (sp_newline : IsTrue (is_newline expand_sp))
      (tab_size : Nat)
      (c : Nat)
      (t : Nat)
      (l : Bool)
      (b : UInt8)
      (valid : coherent tab_size (MkExpandState c t l))
      (sp_input : IsTrue (input_sp b))
    : IsTrue (on_stop tab_size (column_after tab_size (MkExpandState c t l) b)) =
  J
    (λx _. IsTrue (on_stop tab_size (expand_column (next_expand x))))
    Proved
    (sym
      ExpandStep
      (expand_byte False tab_size (MkExpandState c t l) b)
      (MkExpandStep (Cons UInt8 b (Nil UInt8)) expand_start)
      (expand_newline
        False
        tab_size
        (MkExpandState c t l)
        b
        (sp_fact is_newline b sp_input sp_newline)
        (newline_not_backspace b (sp_fact is_newline b sp_input sp_newline))
        (newline_not_tab b (sp_fact is_newline b sp_input sp_newline))))

theorem tab_stops
      (sp_tab : IsTrue (is_tab expand_sp))
      (tab_size : Nat)
      (c : Nat)
      (t : Nat)
      (l : Bool)
      (b : UInt8)
      (valid : coherent tab_size (MkExpandState c t l))
      (sp_input : IsTrue (input_sp b))
    : IsTrue (on_stop tab_size (column_after tab_size (MkExpandState c t l) b)) =
  J
    (λx _. IsTrue (on_stop tab_size (expand_column (next_expand x))))
    (stop_after_gap tab_size c)
    (sym
      ExpandStep
      (expand_byte False tab_size (MkExpandState c t l) b)
      (MkExpandStep
        (held_spaces (stop_distance (expand_width tab_size) c))
        (MkExpandState (add c (stop_distance (expand_width tab_size) c)) Zero l))
      (ht_step
        tab_size
        c
        t
        l
        b
        (sp_fact is_tab b sp_input sp_tab)
        (tab_not_newline b (sp_fact is_tab b sp_input sp_tab))
        (tab_not_backspace b (sp_fact is_tab b sp_input sp_tab))
        valid))

theorem keep_small
      (all : Bool)
      (tab_size : Nat)
      (stops : (c : Nat)
        → (t : Nat)
        → (l : Bool)
        → (b : UInt8)
        → coherent
        tab_size
        (MkExpandState c t l)
        → IsTrue
        (input_sp b)
        → IsTrue
        (on_stop tab_size (column_after tab_size (MkExpandState c t l) b)))
    : (s : UnexpandState)
      → (b : UInt8)
      → coherent tab_size (state_column s)
      → IsTrue (small_ok s)
      → IsTrue (small_ok (unexpand_state (unexpand_byte all tab_size s b))) =
  λs.
    match s {
      MkUnexpandState e h p ↦
        match e {
          MkExpandState c t l ↦
            λb.
              λvalid.
                λok.
                  small_rule
                    tab_size
                    c
                    t
                    l
                    b
                    h
                    p
                    (stops c t l b valid)
                    ok
                    (input_sp b)
                    Refl
                    (is_tab b)
                    (bool_or all l)
                    (held_single tab_size (MkExpandState c t l) h)
                    (expand_on_stop
                      (next_expand (expand_byte False tab_size (MkExpandState c t l) b)))
                    (after_bridge tab_size (MkExpandState c t l) b valid)
        }
    }

theorem keep_on
      (all : Bool)
      (tab_size : Nat)
      (sp_not_newline : IsTrue (bool_not (is_newline expand_sp)))
      (sp_not_tab : IsTrue (bool_not (is_tab expand_sp)))
      (sp_not_backspace : IsTrue (bool_not (is_backspace expand_sp)))
    : (s : UnexpandState)
      → (b : UInt8)
      → coherent tab_size (state_column s)
      → IsTrue (on_ok tab_size all s)
      → IsTrue (on_ok tab_size all (unexpand_state (unexpand_byte all tab_size s b))) =
  λs.
    match s {
      MkUnexpandState e h p ↦
        match e {
          MkExpandState c t l ↦
            λb.
              λvalid.
                λok.
                  on_rule
                    all
                    tab_size
                    c
                    t
                    l
                    b
                    h
                    p
                    (λsp_input.
                      (other_fields
                        tab_size
                        c
                        t
                        l
                        b
                        (sp_fact (λx.bool_not (is_newline x)) b sp_input sp_not_newline)
                        (sp_fact (λx.bool_not (is_backspace x)) b sp_input sp_not_backspace)
                        (sp_fact (λx.bool_not (is_tab x)) b sp_input sp_not_tab)).2)
                    valid
                    ok
                    (input_sp b)
                    Refl
                    (is_tab b)
                    Refl
                    (bool_or all l)
                    Refl
                    (held_single tab_size (MkExpandState c t l) h)
                    (single_bridge tab_size (MkExpandState c t l) h valid)
                    (expand_on_stop
                      (next_expand (expand_byte False tab_size (MkExpandState c t l) b)))
                    (after_bridge tab_size (MkExpandState c t l) b valid)
        }
    }

theorem keep_back
      (all : Bool)
      (tab_size : Nat)
      (sp_not_newline : IsTrue (bool_not (is_newline expand_sp)))
      (sp_not_tab : IsTrue (bool_not (is_tab expand_sp)))
      (sp_backspace : IsTrue (is_backspace expand_sp))
    : (s : UnexpandState)
      → (b : UInt8)
      → coherent tab_size (state_column s)
      → IsTrue (back_ok tab_size all s)
      → IsTrue (back_ok tab_size all (unexpand_state (unexpand_byte all tab_size s b))) =
  λs.
    match s {
      MkUnexpandState e h p ↦
        match e {
          MkExpandState c t l ↦
            λb.
              λvalid.
                λok.
                  back_rule
                    all
                    tab_size
                    c
                    t
                    l
                    b
                    h
                    p
                    (λsp_input.
                      back_fields
                        tab_size
                        c
                        t
                        l
                        b
                        (sp_fact is_backspace b sp_input sp_backspace)
                        (sp_fact (λx. bool_not (is_newline x)) b sp_input sp_not_newline)
                        (sp_fact (λx. bool_not (is_tab x)) b sp_input sp_not_tab))
                    valid
                    ok
                    (input_sp b)
                    Refl
                    (is_tab b)
                    Refl
                    (bool_or all l)
                    Refl
                    (held_single tab_size (MkExpandState c t l) h)
                    (single_bridge tab_size (MkExpandState c t l) h valid)
                    (expand_on_stop
                      (next_expand (expand_byte False tab_size (MkExpandState c t l) b)))
                    (after_bridge tab_size (MkExpandState c t l) b valid)
        }
    }

theorem byte_coherent
      (all : Bool)
      (tab_size : Nat)
      (s : UnexpandState)
      (b : UInt8)
      (valid : coherent tab_size (state_column s))
    : coherent tab_size (state_column (unexpand_state (unexpand_byte all tab_size s b))) =
  J
    (λx _. coherent tab_size x)
    (expand_preserves_coherence False tab_size (state_column s) b valid)
    (sym
      ExpandState
      (state_column (unexpand_state (unexpand_byte all tab_size s b)))
      (next_expand (expand_byte False tab_size (state_column s) b))
      (byte_column all tab_size s b))

theorem keeps_from
      (inv : UnexpandState → Bool)
      (all : Bool)
      (tab_size : Nat)
      (rest : List UInt8)
      (ih : (s : UnexpandState)
        → coherent
        tab_size
        (state_column s)
        → IsTrue
        (inv s)
        → IsTrue
        (inv (unexpand_state (unexpand_step all tab_size s rest))))
    : (step : UnexpandStep)
      → coherent tab_size (state_column (unexpand_state step))
      → IsTrue (inv (unexpand_state step))
      → IsTrue (inv (unexpand_state (unexpand_from all tab_size rest step))) =
  λstep.
    match step {
      MkUnexpandStep e1 s1 ↦
        λvalid.
          λok.
            J
              (λx _. IsTrue (inv x))
              (ih s1 valid ok)
              (sym
                UnexpandState
                (unexpand_state (unexpand_glue e1 (unexpand_step all tab_size s1 rest)))
                (unexpand_state (unexpand_step all tab_size s1 rest))
                (uglue_state e1 (unexpand_step all tab_size s1 rest)))
    }

theorem keeps_list
      (inv : UnexpandState → Bool)
      (all : Bool)
      (tab_size : Nat)
      (keep : (s : UnexpandState)
        → (b : UInt8)
        → coherent
        tab_size
        (state_column s)
        → IsTrue
        (inv s)
        → IsTrue
        (inv (unexpand_state (unexpand_byte all tab_size s b))))
      (xs : List UInt8)
    : (s : UnexpandState)
      → coherent tab_size (state_column s)
      → IsTrue (inv s)
      → IsTrue (inv (unexpand_state (unexpand_step all tab_size s xs))) =
  match xs {
    Nil ↦ λs. λvalid. λok. ok;
    Cons b rest ↦
      λs.
        λvalid.
          λok.
            keeps_from
              inv
              all
              tab_size
              rest
              (keeps_list inv all tab_size keep rest)
              (unexpand_byte all tab_size s b)
              (byte_coherent all tab_size s b valid)
              (keep s b valid ok)
  }

theorem held_bound
      (inv : UnexpandState → Bool)
      (tab_size : Nat)
      (bounds : (s : UnexpandState)
        → IsTrue
        (inv s)
        → IsTrue
        (leq_nat (state_held s) (expand_width tab_size)))
    : (step : UnexpandStep)
      → IsTrue (inv (unexpand_state step))
      → IsTrue (leq_nat (unexpand_held step) (expand_width tab_size)) =
  λstep.
    match step {
      MkUnexpandStep emitted s ↦
        match s {
          MkUnexpandState e h p ↦ λok. bounds (MkUnexpandState e h p) ok
        }
    }

theorem bounded_by
      (inv : UnexpandState → Bool)
      (all : Bool)
      (tab_size : Nat)
      (keep : (s : UnexpandState)
        → (b : UInt8)
        → coherent
        tab_size
        (state_column s)
        → IsTrue
        (inv s)
        → IsTrue
        (inv (unexpand_state (unexpand_byte all tab_size s b))))
      (bounds : (s : UnexpandState)
        → IsTrue
        (inv s)
        → IsTrue
        (leq_nat (state_held s) (expand_width tab_size)))
      (start : IsTrue (inv unexpand_start))
      (xs : List UInt8)
    : IsTrue
        (leq_nat
          (unexpand_held (unexpand_step all tab_size unexpand_start xs))
          (expand_width tab_size)) =
  held_bound
    inv
    tab_size
    bounds
    (unexpand_step all tab_size unexpand_start xs)
    (keeps_list inv all tab_size keep xs unexpand_start (expand_start_coherent tab_size) start)

theorem on_ok_move
      (tab_size : Nat)
      (all : Bool)
      (e : ExpandState)
      (h : Nat)
      (p : Bool)
      (c2 : Nat)
      (l2 : Bool)
      (ec : Equal Nat (expand_column e) c2)
      (el : Equal Bool (expand_leading e) l2)
      (ok : IsTrue (on_ok tab_size all (MkUnexpandState (MkExpandState c2 Zero l2) h p)))
    : IsTrue (on_ok tab_size all (MkUnexpandState e h p)) =
  J
    (λx _.
      IsTrue
        (bool_and
          (leq_nat h (expand_width tab_size))
          (bool_or (on_fits tab_size x h) (bool_not (bool_or all (expand_leading e))))))
    (J
      (λy _.
        IsTrue
          (bool_and
            (leq_nat h (expand_width tab_size))
            (bool_or (on_fits tab_size c2 h) (bool_not (bool_or all y)))))
      ok
      (sym Bool (expand_leading e) l2 el))
    (sym Nat (expand_column e) c2 ec)

theorem back_ok_move
      (tab_size : Nat)
      (all : Bool)
      (e : ExpandState)
      (h : Nat)
      (p : Bool)
      (c2 : Nat)
      (l2 : Bool)
      (ec : Equal Nat (expand_column e) c2)
      (el : Equal Bool (expand_leading e) l2)
      (ok : IsTrue (back_ok tab_size all (MkUnexpandState (MkExpandState c2 Zero l2) h p)))
    : IsTrue (back_ok tab_size all (MkUnexpandState e h p)) =
  J
    (λx _.
      IsTrue
        (bool_and
          (leq_nat h (expand_width tab_size))
          (bool_or (back_fits tab_size x h) (bool_not (bool_or all (expand_leading e))))))
    (J
      (λy _.
        IsTrue
          (bool_and
            (leq_nat h (expand_width tab_size))
            (bool_or (back_fits tab_size c2 h) (bool_not (bool_or all y)))))
      ok
      (sym Bool (expand_leading e) l2 el))
    (sym Nat (expand_column e) c2 ec)

theorem small_bound
      (tab_size : Nat) (s : UnexpandState) (ok : IsTrue (small_ok s))
    : IsTrue (leq_nat (state_held s) (expand_width tab_size)) =
  (proof trans for leq_nat)
    (state_held s)
    (Suc Zero)
    (expand_width tab_size)
    ok
    (one_le_spacing tab_size)

theorem on_bound
      (tab_size : Nat) (all : Bool)
    : (s : UnexpandState)
      → IsTrue (on_ok tab_size all s)
      → IsTrue (leq_nat (state_held s) (expand_width tab_size)) =
  λs.
    match s {
      MkUnexpandState e h p ↦
        λok.
          and_left
            (leq_nat h (expand_width tab_size))
            (bool_or
              (on_fits tab_size (expand_column e) h)
              (bool_not (bool_or all (expand_leading e))))
            ok
    }

theorem back_bound
      (tab_size : Nat) (all : Bool)
    : (s : UnexpandState)
      → IsTrue (back_ok tab_size all s)
      → IsTrue (leq_nat (state_held s) (expand_width tab_size)) =
  λs.
    match s {
      MkUnexpandState e h p ↦
        λok.
          and_left
            (leq_nat h (expand_width tab_size))
            (bool_or
              (back_fits tab_size (expand_column e) h)
              (bool_not (bool_or all (expand_leading e))))
            ok
    }

theorem bounded_for
      (all : Bool) (tab_size : Nat) (xs : List UInt8) (move : SpMove)
    : IsTrue
        (leq_nat
          (unexpand_held (unexpand_step all tab_size unexpand_start xs))
          (expand_width tab_size)) =
  match move {
    MoveReset sp_newline ↦
      bounded_by
        small_ok
        all
        tab_size
        (keep_small all tab_size (reset_stops sp_newline tab_size))
        (small_bound tab_size)
        Proved
        xs;
    MoveStop sp_not_newline sp_tab ↦
      bounded_by
        small_ok
        all
        tab_size
        (keep_small all tab_size (tab_stops sp_tab tab_size))
        (small_bound tab_size)
        Proved
        xs;
    MoveBack sp_not_newline sp_not_tab sp_backspace ↦
      bounded_by
        (back_ok tab_size all)
        all
        tab_size
        (keep_back all tab_size sp_not_newline sp_not_tab sp_backspace)
        (back_bound tab_size all)
        Proved
        xs;
    MoveOn sp_not_newline sp_not_tab sp_not_backspace ↦
      bounded_by
        (on_ok tab_size all)
        all
        tab_size
        (keep_on all tab_size sp_not_newline sp_not_tab sp_not_backspace)
        (on_bound tab_size all)
        Proved
        xs
  }
```

### Expanding a held run

`Classifiers` collects the seven premises of the round trip. With them,
`sp_input_step` expands an SP input as one SP, and `ht_step` expands an HT as
the SPs of the stop distance. `ht_as_spaces` follows: expanding an HT from a
column equals expanding the SPs that reach the same stop. `ext_prefix` and
`ext_append` compare expansions of lists with a common part.

```ken
data Classifiers : Type where {
  MkClassifiers :
    IsTrue (is_tab unexpand_ht)
    → IsTrue (bool_not (is_newline unexpand_ht))
    → IsTrue (bool_not (is_backspace unexpand_ht))
    → IsTrue (bool_not (is_newline expand_sp))
    → IsTrue (bool_not (is_backspace expand_sp))
    → IsTrue (bool_not (is_tab expand_sp))
    → IsTrue (is_blank expand_sp)
    → Classifiers
}

theorem ht_tab_of (f : Classifiers) : IsTrue (is_tab unexpand_ht) =
  match f {
    MkClassifiers a b c d e g k ↦ a
  }

theorem ht_not_newline_of (f : Classifiers) : IsTrue (bool_not (is_newline unexpand_ht)) =
  match f {
    MkClassifiers a b c d e g k ↦ b
  }

theorem ht_not_backspace_of (f : Classifiers) : IsTrue (bool_not (is_backspace unexpand_ht)) =
  match f {
    MkClassifiers a b c d e g k ↦ c
  }

theorem sp_not_newline_of (f : Classifiers) : IsTrue (bool_not (is_newline expand_sp)) =
  match f {
    MkClassifiers a b c d e g k ↦ d
  }

theorem sp_not_backspace_of (f : Classifiers) : IsTrue (bool_not (is_backspace expand_sp)) =
  match f {
    MkClassifiers a b c d e g k ↦ e
  }

theorem sp_not_tab_of (f : Classifiers) : IsTrue (bool_not (is_tab expand_sp)) =
  match f {
    MkClassifiers a b c d e g k ↦ g
  }

theorem sp_blank_of (f : Classifiers) : IsTrue (is_blank expand_sp) =
  match f {
    MkClassifiers a b c d e g k ↦ k
  }

theorem int_apart
      (a : Int) (b : Int) (apart : Equal Int a b → Equal Bool True False)
    : (v : Bool) → Equal Bool (eq_int a b) v → IsTrue (bool_not (eq_int a b)) =
  λv.
    match v {
      True ↦ λe. absurd (apart (int_eq_sound a b e));
      False ↦ λe. J (λw _. IsTrue (bool_not w)) Proved (sym Bool (eq_int a b) False e)
    }

theorem tab_not_newline
      (b : UInt8) (tab : IsTrue (is_tab b))
    : IsTrue (bool_not (is_newline b)) =
  J
    (λx _. IsTrue (bool_not (eq_int x (10 : Int))))
    (int_apart (9 : Int) (10 : Int) (λe. absurd e) (eq_int (9 : Int) (10 : Int)) Proved)
    (sym Int (uint8_to_int b) (9 : Int) (int_eq_sound (uint8_to_int b) (9 : Int) tab))

theorem tab_not_backspace
      (b : UInt8) (tab : IsTrue (is_tab b))
    : IsTrue (bool_not (is_backspace b)) =
  J
    (λx _. IsTrue (bool_not (eq_int x (8 : Int))))
    (int_apart (9 : Int) (8 : Int) (λe. absurd e) (eq_int (9 : Int) (8 : Int)) Proved)
    (sym Int (uint8_to_int b) (9 : Int) (int_eq_sound (uint8_to_int b) (9 : Int) tab))

theorem rep_other
      (f : Classifiers)
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (b : UInt8)
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
      (not_tab : IsTrue (bool_not (is_tab b)))
      (blank : IsTrue (is_blank b))
    : Equal ExpandStep
        (expand_byte False tab_size (rep tab_size c l) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) (rep tab_size (Suc c) l)) =
  let fields =
    other_fields
      tab_size
      c
      (state_cache (next_expand (expand_step False tab_size expand_start (held_spaces c))))
      l
      b
      not_newline
      not_backspace
      not_tab
  in
    step_ext
      (expand_byte False tab_size (rep tab_size c l) b)
      (MkExpandStep (Cons UInt8 b (Nil UInt8)) (rep tab_size (Suc c) l))
      fields.1
      (state_ext
        tab_size
        (next_expand (expand_byte False tab_size (rep tab_size c l) b))
        (rep tab_size (Suc c) l)
        (expand_preserves_coherence
          False
          tab_size
          (rep tab_size c l)
          b
          (rep_coherent f tab_size c l))
        (rep_coherent f tab_size (Suc c) l)
        fields.2.1
        (trans
          Bool
          (expand_leading (next_expand (expand_byte False tab_size (rep tab_size c l) b)))
          (bool_and l (is_blank b))
          l
          fields.2.2
          (and_true_right l (is_blank b) blank)))

theorem sp_step
      (f : Classifiers) (tab_size : Nat) (c : Nat) (l : Bool)
    : Equal ExpandStep
        (expand_byte False tab_size (rep tab_size c l) expand_sp)
        (MkExpandStep (Cons UInt8 expand_sp (Nil UInt8)) (rep tab_size (Suc c) l)) =
  rep_other
    f
    tab_size
    c
    l
    expand_sp
    (sp_not_newline_of f)
    (sp_not_backspace_of f)
    (sp_not_tab_of f)
    (sp_blank_of f)

theorem sp_input_step
      (f : Classifiers)
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (b : UInt8)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
    : Equal ExpandStep
        (expand_byte False tab_size (rep tab_size c l) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) (rep tab_size (Suc c) l)) =
  rep_other
    f
    tab_size
    c
    l
    b
    (sp_fact (λx. bool_not (is_newline x)) b sp_input (sp_not_newline_of f))
    (sp_fact (λx. bool_not (is_backspace x)) b sp_input (sp_not_backspace_of f))
    (sp_fact (λx. bool_not (is_tab x)) b sp_input (sp_not_tab_of f))
    (sp_fact is_blank b sp_input (sp_blank_of f))

theorem cons_both
      (y1 : UInt8)
      (y2 : UInt8)
      (r1 : List UInt8)
      (r2 : List UInt8)
      (ey : Equal UInt8 y1 y2)
      (er : Equal (List UInt8) r1 r2)
    : Equal (List UInt8) (Cons UInt8 y1 r1) (Cons UInt8 y2 r2) =
  J
    (λy _. Equal (List UInt8) (Cons UInt8 y1 r1) (Cons UInt8 y r2))
    (cong (List UInt8) (List UInt8) r1 r2 (Cons UInt8 y1) er)
    ey

fn is_held_space (b : UInt8) : Omega = Equal UInt8 b expand_sp

theorem all_spaces
      (xs : List UInt8)
    : list_all UInt8 is_held_space xs → Equal (List UInt8) xs (held_spaces (length UInt8 xs)) =
  match xs {
    Nil ↦ λall. Proved;
    Cons y rest ↦
      λall.
        elim_trunc
          (Equal
            (List UInt8)
            (Cons UInt8 y rest)
            (held_spaces (length UInt8 (Cons UInt8 y rest))))
          (λpair.
            match pair {
              Both first others ↦
                cons_both
                  y
                  expand_sp
                  rest
                  (held_spaces (length UInt8 rest))
                  first
                  (all_spaces rest others)
            })
          all
  }

theorem expand_eta
      (st : ExpandStep)
    : Equal ExpandStep st (MkExpandStep (expand_emissions st) (next_expand st)) =
  match st {
    MkExpandStep e s ↦ Refl
  }

theorem expand_parts
      (e1 : List UInt8)
      (e2 : List UInt8)
      (n1 : ExpandState)
      (n2 : ExpandState)
      (ee : Equal (List UInt8) e1 e2)
      (en : Equal ExpandState n1 n2)
    : Equal ExpandStep (MkExpandStep e1 n1) (MkExpandStep e2 n2) =
  J
    (λe _. Equal ExpandStep (MkExpandStep e1 n1) (MkExpandStep e n2))
    (cong ExpandState ExpandStep n1 n2 (MkExpandStep e1) en)
    ee

theorem ht_core
      (m : Nat)
      (c : Nat)
      (t : Nat)
      (l : Bool)
      (tb : UInt8)
      (valid : coherent (Suc m) (MkExpandState c t l))
      (tab : IsTrue (is_tab tb))
      (not_newline : IsTrue (bool_not (is_newline tb)))
      (not_backspace : IsTrue (bool_not (is_backspace tb)))
    : Equal ExpandStep
        (expand_byte False (Suc m) (MkExpandState c t l) tb)
        (MkExpandStep
          (held_spaces (stop_distance (Suc m) c))
          (MkExpandState (add c (stop_distance (Suc m) c)) Zero l)) =
  let
    stops =
      expand_stops False (Suc m) c t l tb valid Proved tab Proved not_newline not_backspace;
    step = expand_byte False (Suc m) (MkExpandState c t l) tb;
    width = length UInt8 (expand_emissions step);
    gap = stop_distance (Suc m) c;
    width_gap = unique_distance m c width stops.2.1 stops.2.2.1 stops.2.2.2.1
  in
    trans
      ExpandStep
      step
      (MkExpandStep (expand_emissions step) (next_expand step))
      (MkExpandStep (held_spaces gap) (MkExpandState (add c gap) Zero l))
      (expand_eta step)
      (expand_parts
        (expand_emissions step)
        (held_spaces gap)
        (next_expand step)
        (MkExpandState (add c gap) Zero l)
        (trans
          (List UInt8)
          (expand_emissions step)
          (held_spaces width)
          (held_spaces gap)
          (all_spaces (expand_emissions step) stops.1)
          (cong Nat (List UInt8) width gap held_spaces width_gap))
        (trans
          ExpandState
          (next_expand step)
          (MkExpandState (add c width) Zero l)
          (MkExpandState (add c gap) Zero l)
          stops.2.2.2.2
          (cong Nat ExpandState width gap (λx. MkExpandState (add c x) Zero l) width_gap)))

theorem ht_step
      (tab_size : Nat)
      (c : Nat)
      (t : Nat)
      (l : Bool)
      (tb : UInt8)
      (tab : IsTrue (is_tab tb))
      (not_newline : IsTrue (bool_not (is_newline tb)))
      (not_backspace : IsTrue (bool_not (is_backspace tb)))
    : coherent tab_size (MkExpandState c t l)
      → Equal ExpandStep
        (expand_byte False tab_size (MkExpandState c t l) tb)
        (MkExpandStep
          (held_spaces (stop_distance (expand_width tab_size) c))
          (MkExpandState (add c (stop_distance (expand_width tab_size) c)) Zero l)) =
  match tab_size {
    Zero ↦ λvalid. ht_core Zero c t l tb valid tab not_newline not_backspace;
    Suc k ↦ λvalid. ht_core k c t l tb valid tab not_newline not_backspace
  }

theorem rep_ht
      (f : Classifiers)
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (tb : UInt8)
      (tab : IsTrue (is_tab tb))
      (not_newline : IsTrue (bool_not (is_newline tb)))
      (not_backspace : IsTrue (bool_not (is_backspace tb)))
    : Equal ExpandStep
        (expand_byte False tab_size (rep tab_size c l) tb)
        (MkExpandStep
          (held_spaces (stop_distance (expand_width tab_size) c))
          (rep tab_size (add c (stop_distance (expand_width tab_size) c)) l)) =
  let
    gap = stop_distance (expand_width tab_size) c;
    step =
      ht_step
        tab_size
        c
        (state_cache (next_expand (expand_step False tab_size expand_start (held_spaces c))))
        l
        tb
        tab
        not_newline
        not_backspace
        (rep_coherent f tab_size c l)
  in
    trans
      ExpandStep
      (expand_byte False tab_size (rep tab_size c l) tb)
      (MkExpandStep (held_spaces gap) (MkExpandState (add c gap) Zero l))
      (MkExpandStep (held_spaces gap) (rep tab_size (add c gap) l))
      step
      (cong
        ExpandState
        ExpandStep
        (MkExpandState (add c gap) Zero l)
        (rep tab_size (add c gap) l)
        (λx. MkExpandStep (held_spaces gap) x)
        (state_ext
          tab_size
          (MkExpandState (add c gap) Zero l)
          (rep tab_size (add c gap) l)
          (J
            (λst _. coherent tab_size (next_expand st))
            (expand_preserves_coherence
              False
              tab_size
              (rep tab_size c l)
              tb
              (rep_coherent f tab_size c l))
            step)
          (rep_coherent f tab_size (add c gap) l)
          Refl
          Refl))

theorem spaces_run
      (f : Classifiers) (tab_size : Nat) (l : Bool) (k : Nat)
    : (c : Nat)
      → Equal ExpandStep
        (expand_step False tab_size (rep tab_size c l) (held_spaces k))
        (MkExpandStep (held_spaces k) (rep tab_size (add c k) l)) =
  match k {
    Zero ↦ λc. Refl;
    Suc k2 ↦
      λc.
        trans
          ExpandStep
          (expand_from
            tab_size
            (held_spaces k2)
            (expand_byte False tab_size (rep tab_size c l) expand_sp))
          (expand_glue
            (Cons UInt8 expand_sp (Nil UInt8))
            (expand_step False tab_size (rep tab_size (Suc c) l) (held_spaces k2)))
          (MkExpandStep (held_spaces (Suc k2)) (rep tab_size (add c (Suc k2)) l))
          (cong
            ExpandStep
            ExpandStep
            (expand_byte False tab_size (rep tab_size c l) expand_sp)
            (MkExpandStep (Cons UInt8 expand_sp (Nil UInt8)) (rep tab_size (Suc c) l))
            (expand_from tab_size (held_spaces k2))
            (sp_step f tab_size c l))
          (trans
            ExpandStep
            (expand_glue
              (Cons UInt8 expand_sp (Nil UInt8))
              (expand_step False tab_size (rep tab_size (Suc c) l) (held_spaces k2)))
            (MkExpandStep (held_spaces (Suc k2)) (rep tab_size (add (Suc c) k2) l))
            (MkExpandStep (held_spaces (Suc k2)) (rep tab_size (add c (Suc k2)) l))
            (cong
              ExpandStep
              ExpandStep
              (expand_step False tab_size (rep tab_size (Suc c) l) (held_spaces k2))
              (MkExpandStep (held_spaces k2) (rep tab_size (add (Suc c) k2) l))
              (expand_glue (Cons UInt8 expand_sp (Nil UInt8)))
              (spaces_run f tab_size l k2 (Suc c)))
            (cong
              Nat
              ExpandStep
              (add (Suc c) k2)
              (Suc (add c k2))
              (λx. MkExpandStep (held_spaces (Suc k2)) (rep tab_size x l))
              ((proof suc_l for add) c k2)))
  }

theorem spaces_next
      (f : Classifiers) (tab_size : Nat) (c : Nat) (l : Bool) (k : Nat)
    : Equal ExpandState
        (next_expand (expand_step False tab_size (rep tab_size c l) (held_spaces k)))
        (rep tab_size (add c k) l) =
  cong
    ExpandStep
    ExpandState
    (expand_step False tab_size (rep tab_size c l) (held_spaces k))
    (MkExpandStep (held_spaces k) (rep tab_size (add c k) l))
    next_expand
    (spaces_run f tab_size l k c)

theorem spaces_add
      (h : Nat) (k : Nat)
    : Equal
        (List UInt8)
        (list_append UInt8 (held_spaces h) (held_spaces k))
        (held_spaces (add h k)) =
  match h {
    Zero ↦
      cong
        Nat
        (List UInt8)
        k
        (add Zero k)
        held_spaces
        (sym Nat (add Zero k) k ((proof zero_l for add) k));
    Suc h2 ↦
      trans
        (List UInt8)
        (Cons UInt8 expand_sp (list_append UInt8 (held_spaces h2) (held_spaces k)))
        (Cons UInt8 expand_sp (held_spaces (add h2 k)))
        (held_spaces (add (Suc h2) k))
        (cong
          (List UInt8)
          (List UInt8)
          (list_append UInt8 (held_spaces h2) (held_spaces k))
          (held_spaces (add h2 k))
          (Cons UInt8 expand_sp)
          (spaces_add h2 k))
        (cong
          Nat
          (List UInt8)
          (Suc (add h2 k))
          (add (Suc h2) k)
          held_spaces
          (sym Nat (add (Suc h2) k) (Suc (add h2 k)) ((proof suc_l for add) h2 k)))
  }

theorem chunked_expand
      (tab_size : Nat) (a : ExpandState) (u : List UInt8) (v : List UInt8)
    : Equal ExpandStep
        (expand_step False tab_size a (list_append UInt8 u v))
        (expand_from tab_size v (expand_step False tab_size a u)) =
  expand_chunked False tab_size a u v

theorem from_ext
      (tab_size : Nat) (rest1 : List UInt8) (rest2 : List UInt8) (step : ExpandStep)
    : Equal ExpandStep
        (expand_step False tab_size (next_expand step) rest1)
        (expand_step False tab_size (next_expand step) rest2)
      → Equal ExpandStep (expand_from tab_size rest1 step) (expand_from tab_size rest2 step) =
  match step {
    MkExpandStep e1 s1 ↦
      λe.
        cong
          ExpandStep
          ExpandStep
          (expand_step False tab_size s1 rest1)
          (expand_step False tab_size s1 rest2)
          (expand_glue e1)
          e
  }

theorem ext_append
      (tab_size : Nat)
      (a : ExpandState)
      (u : List UInt8)
      (v : List UInt8)
      (w : List UInt8)
      (e : Equal ExpandStep (expand_step False tab_size a u) (expand_step False tab_size a v))
    : Equal ExpandStep
        (expand_step False tab_size a (list_append UInt8 u w))
        (expand_step False tab_size a (list_append UInt8 v w)) =
  trans
    ExpandStep
    (expand_step False tab_size a (list_append UInt8 u w))
    (expand_from tab_size w (expand_step False tab_size a u))
    (expand_step False tab_size a (list_append UInt8 v w))
    (chunked_expand tab_size a u w)
    (trans
      ExpandStep
      (expand_from tab_size w (expand_step False tab_size a u))
      (expand_from tab_size w (expand_step False tab_size a v))
      (expand_step False tab_size a (list_append UInt8 v w))
      (cong
        ExpandStep
        ExpandStep
        (expand_step False tab_size a u)
        (expand_step False tab_size a v)
        (expand_from tab_size w)
        e)
      (sym
        ExpandStep
        (expand_step False tab_size a (list_append UInt8 v w))
        (expand_from tab_size w (expand_step False tab_size a v))
        (chunked_expand tab_size a v w)))

theorem ext_prefix
      (tab_size : Nat)
      (a : ExpandState)
      (u : List UInt8)
      (rest1 : List UInt8)
      (rest2 : List UInt8)
      (anchor : ExpandState)
      (reached : Equal ExpandState (next_expand (expand_step False tab_size a u)) anchor)
      (e : Equal
        ExpandStep
        (expand_step False tab_size anchor rest1)
        (expand_step False tab_size anchor rest2))
    : Equal ExpandStep
        (expand_step False tab_size a (list_append UInt8 u rest1))
        (expand_step False tab_size a (list_append UInt8 u rest2)) =
  trans
    ExpandStep
    (expand_step False tab_size a (list_append UInt8 u rest1))
    (expand_from tab_size rest1 (expand_step False tab_size a u))
    (expand_step False tab_size a (list_append UInt8 u rest2))
    (chunked_expand tab_size a u rest1)
    (trans
      ExpandStep
      (expand_from tab_size rest1 (expand_step False tab_size a u))
      (expand_from tab_size rest2 (expand_step False tab_size a u))
      (expand_step False tab_size a (list_append UInt8 u rest2))
      (from_ext
        tab_size
        rest1
        rest2
        (expand_step False tab_size a u)
        (J
          (λx _.
            Equal
              ExpandStep
              (expand_step False tab_size x rest1)
              (expand_step False tab_size x rest2))
          e
          (sym ExpandState (next_expand (expand_step False tab_size a u)) anchor reached)))
      (sym
        ExpandStep
        (expand_step False tab_size a (list_append UInt8 u rest2))
        (expand_from tab_size rest2 (expand_step False tab_size a u))
        (chunked_expand tab_size a u rest2)))

theorem single_byte
      (tab_size : Nat)
      (a : ExpandState)
      (b : UInt8)
      (e1 : List UInt8)
      (s1 : ExpandState)
      (step : Equal ExpandStep (expand_byte False tab_size a b) (MkExpandStep e1 s1))
    : Equal ExpandStep
        (expand_step False tab_size a (Cons UInt8 b (Nil UInt8)))
        (MkExpandStep e1 s1) =
  trans
    ExpandStep
    (expand_from tab_size (Nil UInt8) (expand_byte False tab_size a b))
    (MkExpandStep (list_append UInt8 e1 (Nil UInt8)) s1)
    (MkExpandStep e1 s1)
    (cong
      ExpandStep
      ExpandStep
      (expand_byte False tab_size a b)
      (MkExpandStep e1 s1)
      (expand_from tab_size (Nil UInt8))
      step)
    (cong
      (List UInt8)
      ExpandStep
      (list_append UInt8 e1 (Nil UInt8))
      e1
      (λx. MkExpandStep x s1)
      ((proof right_unit for list_append) UInt8 e1))

theorem tab_as_spaces
      (f : Classifiers)
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (t : UInt8)
      (k : Nat)
      (step : Equal
        ExpandStep
        (expand_byte False tab_size (rep tab_size c l) t)
        (MkExpandStep
          (held_spaces (stop_distance (expand_width tab_size) c))
          (rep tab_size (add c (stop_distance (expand_width tab_size) c)) l)))
      (gap : Equal Nat (stop_distance (expand_width tab_size) c) k)
    : Equal ExpandStep
        (expand_step False tab_size (rep tab_size c l) (Cons UInt8 t (Nil UInt8)))
        (expand_step False tab_size (rep tab_size c l) (held_spaces k)) =
  trans
    ExpandStep
    (expand_step False tab_size (rep tab_size c l) (Cons UInt8 t (Nil UInt8)))
    (MkExpandStep
      (held_spaces (stop_distance (expand_width tab_size) c))
      (rep tab_size (add c (stop_distance (expand_width tab_size) c)) l))
    (expand_step False tab_size (rep tab_size c l) (held_spaces k))
    (single_byte
      tab_size
      (rep tab_size c l)
      t
      (held_spaces (stop_distance (expand_width tab_size) c))
      (rep tab_size (add c (stop_distance (expand_width tab_size) c)) l)
      step)
    (J
      (λx _.
        Equal
          ExpandStep
          (MkExpandStep
            (held_spaces (stop_distance (expand_width tab_size) c))
            (rep tab_size (add c (stop_distance (expand_width tab_size) c)) l))
          (expand_step False tab_size (rep tab_size c l) (held_spaces x)))
      (sym
        ExpandStep
        (expand_step
          False
          tab_size
          (rep tab_size c l)
          (held_spaces (stop_distance (expand_width tab_size) c)))
        (MkExpandStep
          (held_spaces (stop_distance (expand_width tab_size) c))
          (rep tab_size (add c (stop_distance (expand_width tab_size) c)) l))
        (spaces_run f tab_size l (stop_distance (expand_width tab_size) c) c))
      gap)

theorem ht_as_spaces
      (f : Classifiers)
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (k : Nat)
      (gap : Equal Nat (stop_distance (expand_width tab_size) c) k)
    : Equal ExpandStep
        (expand_step False tab_size (rep tab_size c l) (Cons UInt8 unexpand_ht (Nil UInt8)))
        (expand_step False tab_size (rep tab_size c l) (held_spaces k)) =
  tab_as_spaces
    f
    tab_size
    c
    l
    unexpand_ht
    k
    (rep_ht
      f
      tab_size
      c
      l
      unexpand_ht
      (ht_tab_of f)
      (ht_not_newline_of f)
      (ht_not_backspace_of f))
    gap

theorem input_tab_as_spaces
      (f : Classifiers)
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (b : UInt8)
      (k : Nat)
      (tab : IsTrue (is_tab b))
      (gap : Equal Nat (stop_distance (expand_width tab_size) c) k)
    : Equal ExpandStep
        (expand_step False tab_size (rep tab_size c l) (Cons UInt8 b (Nil UInt8)))
        (expand_step False tab_size (rep tab_size c l) (held_spaces k)) =
  tab_as_spaces
    f
    tab_size
    c
    l
    b
    k
    (rep_ht f tab_size c l b tab (tab_not_newline b tab) (tab_not_backspace b tab))
    gap
```

### Stop arithmetic

`distance_run` says that walking `h` columns short of the next stop leaves
the remaining distance. `unique_distance` says the stop distance is the only
gap between one and the spacing that lands on a multiple of the spacing. That
links the counting definition to `expand_stops`, which states the spaces of a
converted HT through `Divides`.

```ken
theorem lt_irrefl (x : Nat) : IsTrue (lt_nat x x) → Bottom =
  match x {
    Zero ↦ λh. absurd h;
    Suc x2 ↦ lt_irrefl x2
  }

theorem lt_suc_irrefl (x : Nat) : IsTrue (lt_nat (Suc x) x) → Bottom =
  match x {
    Zero ↦ λh. absurd h;
    Suc x2 ↦ lt_suc_irrefl x2
  }

theorem lt_suc_left (a : Nat) : (b : Nat) → IsTrue (lt_nat (Suc a) b) → IsTrue (lt_nat a b) =
  λb.
    match b {
      Zero ↦ λh. absurd h;
      Suc b2 ↦
        match a {
          Zero ↦ λh. Proved;
          Suc a2 ↦ λh. lt_suc_left a2 b2 h
        }
    }

theorem and_left (x : Bool) (y : Bool) : IsTrue (bool_and x y) → IsTrue x =
  match x {
    True ↦ λh. Proved;
    False ↦ λh. absurd h
  }

theorem and_right (x : Bool) (y : Bool) : IsTrue (bool_and x y) → IsTrue y =
  match x {
    True ↦ λh. h;
    False ↦ λh. absurd h
  }

theorem one_of_is_one (x : Nat) : IsTrue (is_one x) → Equal Nat x (Suc Zero) =
  match x {
    Zero ↦ λh. absurd h;
    Suc x1 ↦
      match x1 {
        Zero ↦ λh. Proved;
        Suc x2 ↦ λh. absurd h
      }
  }

theorem one_lt
      (x : Nat)
    : IsTrue (lt_nat Zero x) → Equal Bool (is_one x) False → IsTrue (lt_nat (Suc Zero) x) =
  match x {
    Zero ↦ λpos. absurd pos;
    Suc x1 ↦
      match x1 {
        Zero ↦ λpos. λnot_one. absurd not_one;
        Suc x2 ↦ λpos. λnot_one. Proved
      }
  }

theorem distance_positive
      (m : Nat) (g : Nat)
    : IsTrue (lt_nat Zero (distance_after (Suc m) g)) =
  match g {
    Zero ↦ Proved;
    Suc g1 ↦
      match g1 {
        Zero ↦ Proved;
        Suc g2 ↦ Proved
      }
  }

theorem stop_distance_positive
      (m : Nat) (c : Nat)
    : IsTrue (lt_nat Zero (stop_distance (Suc m) c)) =
  match c {
    Zero ↦ Proved;
    Suc c2 ↦ distance_positive m (stop_distance (Suc m) c2)
  }

theorem spacing_distance_positive
      (tab_size : Nat) (c : Nat)
    : IsTrue (lt_nat Zero (stop_distance (expand_width tab_size) c)) =
  match tab_size {
    Zero ↦ stop_distance_positive Zero c;
    Suc k ↦ stop_distance_positive k c
  }

theorem distance_step
      (n : Nat) (h : Nat) (d : Nat) (g : Nat)
    : Equal Nat (add h g) d
      → IsTrue (lt_nat (Suc h) d)
      → Equal Nat (add (Suc h) (distance_after n g)) d =
  match g {
    Zero ↦
      λsum.
        λlt.
          absurd (lt_suc_irrefl h (J (λx _. IsTrue (lt_nat (Suc h) x)) lt (sym Nat h d sum)));
    Suc g1 ↦
      match g1 {
        Zero ↦
          λsum.
            λlt.
              absurd
                (lt_irrefl
                  (Suc h)
                  (J (λx _. IsTrue (lt_nat (Suc h) x)) lt (sym Nat (Suc h) d sum)));
        Suc g2 ↦
          λsum.
            λlt.
              trans
                Nat
                (add (Suc h) (Suc g2))
                (Suc (Suc (add h g2)))
                d
                (cong
                  Nat
                  Nat
                  (add (Suc h) g2)
                  (Suc (add h g2))
                  Suc
                  ((proof suc_l for add) h g2))
                sum
      }
  }

theorem distance_run
      (n : Nat) (ca : Nat) (h : Nat)
    : IsTrue (lt_nat h (stop_distance n ca))
      → Equal Nat (add h (stop_distance n (add ca h))) (stop_distance n ca) =
  match h {
    Zero ↦ λlt. (proof zero_l for add) (stop_distance n ca);
    Suc h2 ↦
      λlt.
        distance_step
          n
          h2
          (stop_distance n ca)
          (stop_distance n (add ca h2))
          (distance_run n ca h2 (lt_suc_left h2 (stop_distance n ca) lt))
          lt
  }

theorem distance_grows
      (n : Nat)
      (ca : Nat)
      (h : Nat)
      (run : IsTrue (lt_nat h (stop_distance n ca)))
      (open : Equal Bool (is_one (stop_distance n (add ca h))) False)
    : IsTrue (lt_nat (Suc h) (stop_distance n ca)) =
  grows_by
    h
    (stop_distance n ca)
    (stop_distance n (add ca h))
    (distance_run n ca h run)
    run
    open

theorem grows_by
      (h : Nat) (d : Nat) (g : Nat)
    : Equal Nat (add h g) d
      → IsTrue (lt_nat h d)
      → Equal Bool (is_one g) False
      → IsTrue (lt_nat (Suc h) d) =
  match g {
    Zero ↦
      λsum.
        λrun. λopen. absurd (lt_irrefl h (J (λx _. IsTrue (lt_nat h x)) run (sym Nat h d sum)));
    Suc g1 ↦
      match g1 {
        Zero ↦ λsum. λrun. λopen. absurd open;
        Suc g2 ↦ λsum. λrun. λopen. J (λx _. IsTrue (lt_nat (Suc h) x)) (lt_suc_add h g2) sum
      }
  }

theorem lt_suc_add (h : Nat) (g2 : Nat) : IsTrue (lt_nat (Suc h) (add h (Suc (Suc g2)))) =
  match g2 {
    Zero ↦ (proof self_suc for lt_nat) (Suc h);
    Suc g3 ↦ lt_suc_add_step h g3 (lt_suc_add h g3)
  }

theorem lt_suc_add_step
      (h : Nat) (g3 : Nat)
    : IsTrue (lt_nat (Suc h) (add h (Suc (Suc g3))))
      → IsTrue (lt_nat (Suc h) (add h (Suc (Suc (Suc g3))))) =
  λprev. lt_to_suc (Suc h) (add h (Suc (Suc g3))) prev

theorem lt_to_suc (a : Nat) : (b : Nat) → IsTrue (lt_nat a b) → IsTrue (lt_nat a (Suc b)) =
  λb.
    match b {
      Zero ↦ λh. absurd h;
      Suc b2 ↦
        match a {
          Zero ↦ λh. Proved;
          Suc a2 ↦ λh. lt_to_suc a2 b2 h
        }
    }

theorem bounded_sum_zero (x : Nat) (n : Nat) : IsTrue (leq_nat (add x n) n) → Equal Nat x Zero =
  match n {
    Zero ↦
      match x {
        Zero ↦ λh. Proved;
        Suc x2 ↦ λh. absurd h
      };
    Suc n2 ↦ λh. bounded_sum_zero x n2 h
  }

theorem only_multiple
      (m : Nat) (k : Nat) (q : Nat)
    : Equal Nat (add Zero k) (mul (Suc m) q)
      → IsTrue (lt_nat Zero k)
      → IsTrue (leq_nat k (Suc m))
      → Equal Nat k (Suc m) =
  match q {
    Zero ↦
      λeq.
        λpos.
          λbound.
            absurd
              (J
                (λx _. IsTrue (lt_nat Zero x))
                pos
                (trans
                  Nat
                  k
                  (add Zero k)
                  Zero
                  (sym Nat (add Zero k) k ((proof zero_l for add) k))
                  eq));
    Suc q2 ↦
      λeq.
        λpos.
          λbound.
            only_multiple_suc
              m
              k
              (mul (Suc m) q2)
              (trans
                Nat
                k
                (add Zero k)
                (add (mul (Suc m) q2) (Suc m))
                (sym Nat (add Zero k) k ((proof zero_l for add) k))
                eq)
              bound
  }

theorem only_multiple_suc
      (m : Nat)
      (k : Nat)
      (lower : Nat)
      (k_is : Equal Nat k (add lower (Suc m)))
      (bound : IsTrue (leq_nat k (Suc m)))
    : Equal Nat k (Suc m) =
  trans
    Nat
    k
    (add lower (Suc m))
    (Suc m)
    k_is
    (trans
      Nat
      (add lower (Suc m))
      (add Zero (Suc m))
      (Suc m)
      (cong
        Nat
        Nat
        lower
        Zero
        (λx. add x (Suc m))
        (bounded_sum_zero lower (Suc m) (J (λx _. IsTrue (leq_nat x (Suc m))) bound k_is)))
      ((proof zero_l for add) (Suc m)))

fn cancel_multiple
      (m : Nat) (c2 : Nat) (q : Nat)
    : Equal Nat (add (Suc c2) (Suc m)) (mul (Suc m) q) → Divides (Suc m) (Suc c2) =
  match q {
    Zero ↦ λeq. absurd eq;
    Suc q2 ↦
      λeq. MkDivides (Suc m) (Suc c2) q2 (add_cancel_r (Suc c2) (mul (Suc m) q2) (Suc m) eq)
  }

theorem after_suc
      (n : Nat) (k : Nat)
    : IsTrue (lt_nat Zero k) → Equal Nat k (distance_after n (Suc k)) =
  match k {
    Zero ↦ λpos. absurd pos;
    Suc k2 ↦ λpos. Refl
  }

theorem distance_case
      (m : Nat)
      (c2 : Nat)
      (k : Nat)
      (ih : (j : Nat)
        → IsTrue
        (lt_nat Zero j)
        → IsTrue
        (leq_nat j (Suc m))
        → Divides
        (Suc m)
        (add c2 j)
        → Equal
        Nat
        j
        (stop_distance (Suc m) c2))
      (pos : IsTrue (lt_nat Zero k))
      (bound : IsTrue (leq_nat k (Suc m)))
      (div : Divides (Suc m) (add (Suc c2) k))
    : (below : Bool)
      → Equal Bool (lt_nat k (Suc m)) below
      → Equal Nat k (distance_after (Suc m) (stop_distance (Suc m) c2)) =
  λbelow.
    match below {
      True ↦
        λlt.
          J
            (λx _. Equal Nat k (distance_after (Suc m) x))
            (after_suc (Suc m) k pos)
            (ih
              (Suc k)
              Proved
              ((proof to_leq_suc for lt_nat) k (Suc m) lt)
              (J (λx _. Divides (Suc m) x) div ((proof suc_l for add) c2 k)));
      False ↦
        λnot_lt.
          full_gap
            m
            c2
            k
            ih
            ((proof antisym for leq_nat)
              k
              (Suc m)
              bound
              ((proof false_reverse_leq for lt_nat) k (Suc m) not_lt))
            div
    }

theorem full_gap
      (m : Nat)
      (c2 : Nat)
      (k : Nat)
      (ih : (j : Nat)
        → IsTrue
        (lt_nat Zero j)
        → IsTrue
        (leq_nat j (Suc m))
        → Divides
        (Suc m)
        (add c2 j)
        → Equal
        Nat
        j
        (stop_distance (Suc m) c2))
      (full : Equal Nat k (Suc m))
      (div : Divides (Suc m) (add (Suc c2) k))
    : Equal Nat k (distance_after (Suc m) (stop_distance (Suc m) c2)) =
  J
    (λx _. Equal Nat k (distance_after (Suc m) x))
    full
    (ih
      (Suc Zero)
      Proved
      Proved
      (match J (λx _.Divides (Suc m) (add (Suc c2) x)) div full {
        MkDivides q eq ↦ cancel_multiple m c2 q eq
      }))

theorem unique_distance
      (m : Nat) (c : Nat)
    : (k : Nat)
      → IsTrue (lt_nat Zero k)
      → IsTrue (leq_nat k (Suc m))
      → Divides (Suc m) (add c k)
      → Equal Nat k (stop_distance (Suc m) c) =
  match c {
    Zero ↦
      λk.
        λpos.
          λbound.
            λdiv.
              match div {
                MkDivides q eq ↦ only_multiple m k q eq pos bound
              };
    Suc c2 ↦
      λk.
        λpos.
          λbound.
            λdiv.
              distance_case m c2 k (unique_distance m c2) pos bound div (lt_nat k (Suc m)) Refl
  }
```

## Design notes

**A held count, not held bytes.** Only SPs are held, so the state records how
many. The count, not the column, is what the bound limits; the column itself
is unbounded.

**Test results as arguments.** As in `Data.Text.Expand`, a dependent `match`
on a byte comparison refines only the occurrences written as that
comparison. `unexpand_rule` takes the tests as arguments, and each proof
passes the computed values to a lemma that splits on a variable.

**The cache in the rules, the column in the proofs.** The byte rules read
`expand_on_stop` and never count. The round trip and the bound argue about
columns with the proof-side `on_stop` and `stop_distance`, which count down
with the column instead of computing a remainder, so their facts follow by
induction on the column. `stop_bridge` equates the two tests on every
coherent state through the two bridge laws of `Data.Text.Expand`, and
`steps_coherent` carries coherence from `unexpand_start` along any input.
`unique_distance` is the one bridge to the divisibility form of
`expand_stops`.

**States rebuilt from their fields.** This package cannot spell the stop
distance that `Data.Text.Expand` caches. `rep` builds a coherent state from a
column and a leading flag, and `state_ext` shows that two coherent states
with the same column and flag are equal. The round trip compares states in
that form.

**An anchor for the round trip.** A held run is compared from the column
where it started, not from the current column. From there, the old held SPs
followed by the byte and the new emissions followed by the new held SPs
expand to the same bytes and the same state, so the comparison composes byte
by byte.

**The bound by cases on SP.** The round trip states its classifier facts as
premises. The bound has none, so its proof covers each way the expansion
could treat an SP byte. Only the ordinary-byte case describes the real SP;
the other three cases cost a few lemmas and keep the statement free of
premises.

## References

- POSIX `unexpand` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/unexpand.html> —
  tab stops, the `-a` option, and the leading-blank default.

## Trust & derivation

1. **Spec.** Spec §81,
   [Converting blanks to tabs at fixed stops](../../../../spec/50-stdlib/81-tab-unexpansion.md).
2. **Public API.** `unexpand_ht`, `UnexpandState` and `MkUnexpandState`,
   `unexpand_start`, `UnexpandStep` and `MkUnexpandStep`, `unexpand_byte`,
   `unexpand_step`, `unexpand_finish`, `unexpand_list`, `unexpand_bytes`, and
   the theorems `unexpand_round_trip`, `unexpand_column_agreement`,
   `unexpand_chunked`, `unexpand_bounded`, `unexpand_single_blank`,
   `unexpand_converts`, `unexpand_tab_absorbs` and `unexpand_leading_scope`.
   Every other declaration is private.
3. **Source map.**

   | Reader task | Section |
   |---|---|
   | Carry held spaces across chunks | [State and steps](#state-and-steps) |
   | Read the per-byte rules and the stops | [The byte rules](#the-byte-rules) |
   | Finish once at the end of input | [Using it](#using-it) |
   | Read a law's proof | [Laws & proofs](#laws--proofs) |

4. **Derivation path.** Every operation is a structural recursion on built-in
   `List UInt8` or `Nat`, or a case analysis on constructors. The column comes
   from `expand_byte`; SP is tested with `uint8_deceq_eq`, and the `Bytes`
   operation uses `bytes_to_list` and `list_to_bytes`. The package uses
   `ExpandState`, `MkExpandState`, `ExpandStep`, `MkExpandStep`, `expand_start`,
   `expand_column`, `expand_leading`, `expand_on_stop`, `expand_width`,
   `coherent`, `expand_sp`, `is_tab`, `is_backspace`, `expand_byte`,
   `expand_step`, `expand_list`, the theorems `expand_newline`,
   `expand_backspace`, `expand_other`, `expand_chunked`,
   `expand_start_coherent`, `expand_preserves_coherence` and
   `expand_divides_on_stop`, and the functions `expand_stops` and
   `expand_on_stop_divides` from `Data.Text.Expand`; `is_newline` from
   `Data.Text.Lines`; `is_blank` from `Data.Text.Fold`; `Divides` and
   `MkDivides` from `Algorithm.Numeric.Gcd`; `list_append`, its `assoc` and
   `right_unit` proofs, and `list_all` from `Data.Collections.Derived`; `length`
   from `Data.Collections.List`; `add`, `add_cancel_r`, `mul` and the `zero_l`,
   `suc_l` and `comm` proofs for `add` from `Data.Numeric.Nat.Arithmetic`;
   `sub`, `lt_nat`, its order proofs, and `leq_nat_add_left_bound` from
   `Data.Numeric.Nat.Order`; `IsTrue`, `leq_nat` and its `refl`, `trans` and
   `antisym` proofs, `bool_and`, `bool_not`, `bool_or`, `uint8_deceq_eq` and
   `uint8_deceq_sound` from `Core.Classes.LawfulClasses`; `Both` from
   `Core.Logic.And`; `And` from `Core.Logic.Conjunction`; and `cong`, `sym` and
   `trans` from `Core.Logic.Transport`.
5. **`trusted_base()` delta.** **Zero.** The entry declares no postulate,
   `Axiom`, foreign declaration or primitive, and loading it leaves the
   `trusted_base()` identity set unchanged. The byte-disjointness lemmas use
   the prelude's `int_eq_sound`, which is already in the identity set. No law
   needs kernel conversion of `bytes_to_list` or `uint8_to_int`.
6. **Proof families.** `unexpand_round_trip` rests on `round_list`,
   `byte_round`, `reached_state`, `ht_as_spaces`, `unique_distance`, and the
   coherence lemmas `rep_coherent`, `state_ext`, `estate_eta` and
   `stop_bridge`.
   `unexpand_column_agreement` rests on `column_agree` and `byte_column`.
   `unexpand_chunked` rests on `ustep_parts`, `uchunk_emissions` and
   `uchunk_state`. `unexpand_bounded` rests on `classify_move`, `bounded_by`,
   `byte_coherent`, `after_bridge` and the rule lemmas `small_rule`,
   `on_rule` and `back_rule`. `unexpand_single_blank` rests on `l5_first`,
   `held_single_flushes` and `second_converts`;
   `unexpand_converts`, `unexpand_tab_absorbs` and `unexpand_leading_scope`
   rest on `rule_converts`, `rule_absorbs` and `rule_copies`.
7. **Consumers.** The coreutils `unexpand` client.
8. **Validation.** A targeted elaborator test checks the trust identity set
   and the eight laws at their stated types, evaluates the spec's worked rows
   whole and split inside a held run, and runs mutation controls for the held
   count at a chunk split, a held single before a nonblank, and the HT for a
   held single.
