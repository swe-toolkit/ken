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
consumed, the number `h` of held SPs, and whether the previous input byte was
a blank (`p`). Only SPs are ever held, so a count records them. A step
`MkUnexpandStep emitted next` holds one call's emissions in order and the
complete state for the next call. `unexpand_start` is the start of a line
with nothing held.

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
    expand_chunked)

import Data.Text.Fold (is_blank)

import Data.Text.Lines (is_newline)

pub const unexpand_ht : UInt8 = (9 : UInt8)

pub data UnexpandState = MkUnexpandState ExpandState Nat Bool

export MkUnexpandState

pub const unexpand_start : UnexpandState = MkUnexpandState expand_start Zero False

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
        (bool_or all (leading e))
        (held_single tab_size (column e) h)
        (on_stop tab_size (column_after tab_size e b))
  }
```

### The byte rules

Every byte advances the expansion state through `expand_byte False
tab_size`, whatever the mode and the byte, so the column is always the
column of `Data.Text.Expand`. `effective_spacing` treats a zero `tab_size`
as one, and a stop is a column divisible by the spacing, column zero
included.

`stop_distance n c` counts the columns from `c` to the next stop after it.
It recurses on the column: from column zero the next stop is `n` away, and
from a later column it is one less than from the column before, or `n` again
when that column was one short of a stop. `on_stop` reads stops off the
count: column zero is a stop, and column `c + 1` is a stop when the distance
from `c` is one. No division is needed.

`unexpand_byte` computes each test once and passes the results to
`unexpand_rule`: whether the byte is SP (`input_sp`), whether it is HT
(`is_tab`), whether conversion is eligible (`all`, or the incoming leading
flag), whether the state holds a single SP that sits on a stop
(`held_single`), and whether the byte's own column is a stop. The SP test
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
  copied. The count returns to zero and the previous byte is nonblank.

`held_spaces h` is `h` copies of `expand_sp`, and `leading` reads the leading
flag of an expansion state.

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
            (MkUnexpandState next Zero False)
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

fn column_after (tab_size : Nat) (e : ExpandState) (b : UInt8) : Nat =
  column (next_expand (expand_byte False tab_size e b))

fn column (e : ExpandState) : Nat =
  match e {
    MkExpandState c l ↦ c
  }

fn next_expand (step : ExpandStep) : ExpandState =
  match step {
    MkExpandStep emitted s ↦ s
  }

fn input_blank (b : UInt8) : Bool = bool_or (input_sp b) (is_tab b)

fn input_sp (b : UInt8) : Bool = uint8_deceq_eq b expand_sp

fn held_single (tab_size : Nat) (c : Nat) (h : Nat) : Bool =
  bool_and (is_one h) (on_stop tab_size c)

fn on_stop (tab_size : Nat) (c : Nat) : Bool =
  match c {
    Zero ↦ True;
    Suc c2 ↦ is_one (stop_distance (effective_spacing tab_size) c2)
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

fn is_one (h : Nat) : Bool =
  match h {
    Zero ↦ False;
    Suc k ↦
      match k {
        Zero ↦ True;
        Suc rest ↦ False
      }
  }

fn effective_spacing (tab_size : Nat) : Nat =
  match tab_size {
    Zero ↦ Suc Zero;
    Suc k ↦ Suc k
  }

fn held_spaces (h : Nat) : List UInt8 =
  match h {
    Zero ↦ Nil UInt8;
    Suc k ↦ Cons UInt8 expand_sp (held_spaces k)
  }

fn leading (e : ExpandState) : Bool =
  match e {
    MkExpandState c l ↦ l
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
      (all : Bool) (tab_size : Nat) (c : Nat) (l : Bool) (sp : UInt8) (b : UInt8)
    : List UInt8 =
  unexpand_emissions
    (unexpand_step
      all
      tab_size
      (MkUnexpandState (MkExpandState c l) Zero False)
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
      False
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

**Bound.** From `unexpand_start`, the held count never exceeds the spacing.

```ken
pub theorem unexpand_bounded
      (all : Bool) (tab_size : Nat) (xs : List UInt8)
    : IsTrue
        (leq_nat
          (unexpand_held (unexpand_step all tab_size unexpand_start xs))
          (effective_spacing tab_size)) =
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

**A single blank.** From a state with nothing held after a nonblank, an
eligible SP that reaches a stop stays SP when a nonblank follows. When a blank
follows, and the step keeps the leading flag, the two-byte step starts with
HT.

```ken
pub theorem unexpand_single_blank
      (all : Bool)
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (b : UInt8)
      (following : UInt8)
      (c_prime : Nat)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (eligible : IsTrue (bool_or all l))
      (advanced : Equal Nat (column_after tab_size (MkExpandState c l) b) c_prime)
      (stop : IsTrue (on_stop tab_size c_prime))
    : And
        ((nonblank : IsTrue (bool_not (input_blank following)))
          → Equal
          (List UInt8)
          (l5_emissions all tab_size c l b following)
          (Cons UInt8 expand_sp (Cons UInt8 following (Nil UInt8))))
        ((blank : IsTrue (input_blank following))
          → (first : Equal
            ExpandStep
            (expand_byte False tab_size (MkExpandState c l) b)
            (MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState c_prime l)))
          → starts_with_unexpand_ht
          (l5_emissions all tab_size c l b following)) =
  let reached =
    l5_first all tab_size c l b following c_prime sp_input eligible advanced stop
  in
    (single_blank_then_nonblank all tab_size c l b following reached,
      single_blank_then_blank all tab_size c l b following c_prime eligible stop reached)

theorem single_blank_then_nonblank
      (all : Bool)
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (b : UInt8)
      (following : UInt8)
      (reached : Equal
        (List UInt8)
        (l5_emissions all tab_size c l b following)
        (after_held
          all
          tab_size
          following
          (next_expand (expand_byte False tab_size (MkExpandState c l) b))))
      (nonblank : IsTrue (bool_not (input_blank following)))
    : Equal
        (List UInt8)
        (l5_emissions all tab_size c l b following)
        (Cons UInt8 expand_sp (Cons UInt8 following (Nil UInt8))) =
  trans
    (List UInt8)
    (l5_emissions all tab_size c l b following)
    (after_held
      all
      tab_size
      following
      (next_expand (expand_byte False tab_size (MkExpandState c l) b)))
    (Cons UInt8 expand_sp (Cons UInt8 following (Nil UInt8)))
    reached
    (held_single_flushes
      all
      tab_size
      following
      (next_expand (expand_byte False tab_size (MkExpandState c l) b))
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
      (bool_or all (leading next))
      (held_single tab_size (column next) (Suc Zero))
      (on_stop tab_size (column_after tab_size next following))
      nonblank)

theorem single_blank_then_blank
      (all : Bool)
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (b : UInt8)
      (following : UInt8)
      (c_prime : Nat)
      (eligible : IsTrue (bool_or all l))
      (stop : IsTrue (on_stop tab_size c_prime))
      (reached : Equal
        (List UInt8)
        (l5_emissions all tab_size c l b following)
        (after_held
          all
          tab_size
          following
          (next_expand (expand_byte False tab_size (MkExpandState c l) b))))
      (blank : IsTrue (input_blank following))
      (first : Equal
        ExpandStep
        (expand_byte False tab_size (MkExpandState c l) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState c_prime l)))
    : starts_with_unexpand_ht (l5_emissions all tab_size c l b following) =
  J
    (λx _. starts_with_unexpand_ht x)
    (held_single_converts all tab_size c l b following c_prime eligible stop blank first)
    (sym
      (List UInt8)
      (l5_emissions all tab_size c l b following)
      (after_held
        all
        tab_size
        following
        (next_expand (expand_byte False tab_size (MkExpandState c l) b)))
      reached)

theorem held_single_converts
      (all : Bool)
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (b : UInt8)
      (following : UInt8)
      (c_prime : Nat)
      (eligible : IsTrue (bool_or all l))
      (stop : IsTrue (on_stop tab_size c_prime))
      (blank : IsTrue (input_blank following))
      (first : Equal
        ExpandStep
        (expand_byte False tab_size (MkExpandState c l) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState c_prime l)))
    : starts_with_unexpand_ht
        (after_held
          all
          tab_size
          following
          (next_expand (expand_byte False tab_size (MkExpandState c l) b))) =
  J
    (λe _. starts_with_unexpand_ht (after_held all tab_size following e))
    (second_converts
      following
      (next_expand (expand_byte False tab_size (MkExpandState c_prime l) following))
      (input_sp following)
      (is_tab following)
      (bool_or all l)
      (on_stop tab_size c_prime)
      (on_stop tab_size (column_after tab_size (MkExpandState c_prime l) following))
      blank
      eligible
      stop)
    (sym
      ExpandState
      (next_expand (expand_byte False tab_size (MkExpandState c l) b))
      (MkExpandState c_prime l)
      (cong
        ExpandStep
        ExpandState
        (expand_byte False tab_size (MkExpandState c l) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState c_prime l))
        next_expand
        first))
```

**Conversion.** After a blank, an eligible SP that reaches a stop emits one HT
for its run, or two when a held single precedes it, and leaves nothing held.

```ken
pub theorem unexpand_converts
      (all : Bool)
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (h : Nat)
      (b : UInt8)
      (sp_input : IsTrue (input_sp b))
      (eligible : IsTrue (bool_or all l))
      (stop : IsTrue (on_stop tab_size (column_after tab_size (MkExpandState c l) b)))
    : And
        (Equal
          (List UInt8)
          (unexpand_emissions
            (unexpand_byte all tab_size (MkUnexpandState (MkExpandState c l) h True) b))
          (l6_emissions (held_single tab_size c h)))
        (Equal
          Nat
          (unexpand_held
            (unexpand_byte all tab_size (MkUnexpandState (MkExpandState c l) h True) b))
          Zero) =
  rule_converts
    b
    (next_expand (expand_byte False tab_size (MkExpandState c l) b))
    h
    (input_sp b)
    (is_tab b)
    (bool_or all l)
    (held_single tab_size c h)
    (on_stop tab_size (column_after tab_size (MkExpandState c l) b))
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
      (c : Nat)
      (l : Bool)
      (h : Nat)
      (p : Bool)
      (b : UInt8)
      (not_sp : IsTrue (bool_not (input_sp b)))
      (tab : IsTrue (is_tab b))
      (eligible : IsTrue (bool_or all l))
      (not_single : IsTrue (bool_not (held_single tab_size c h)))
    : And
        (Equal
          (List UInt8)
          (unexpand_emissions
            (unexpand_byte all tab_size (MkUnexpandState (MkExpandState c l) h p) b))
          (Cons UInt8 b (Nil UInt8)))
        (Equal
          Nat
          (unexpand_held
            (unexpand_byte all tab_size (MkUnexpandState (MkExpandState c l) h p) b))
          Zero) =
  rule_absorbs
    b
    (next_expand (expand_byte False tab_size (MkExpandState c l) b))
    h
    p
    (input_sp b)
    (is_tab b)
    (bool_or all l)
    (held_single tab_size c h)
    (on_stop tab_size (column_after tab_size (MkExpandState c l) b))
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
      (c : Nat)
      (h : Nat)
      (p : Bool)
      (b : UInt8)
      (blank : IsTrue (input_blank b))
    : Equal
        (List UInt8)
        (unexpand_emissions
          (unexpand_byte False tab_size (MkUnexpandState (MkExpandState c False) h p) b))
        (Cons UInt8 b (Nil UInt8)) =
  rule_copies
    b
    (next_expand (expand_byte False tab_size (MkExpandState c False) b))
    h
    p
    (input_sp b)
    (is_tab b)
    (held_single tab_size c h)
    (on_stop tab_size (column_after tab_size (MkExpandState c False) b))
    blank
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
        (bool_or all (leading e))
        (held_single tab_size (column e) h)
        (on_stop tab_size (column_after tab_size e b))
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
`first_space_preserves` shows that an SP input advances the column by one and
keeps the leading flag, given that SP is not HT and is blank.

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
      (c : Nat)
      (l : Bool)
      (b : UInt8)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (other : IsTrue
        (bool_not (bool_and (is_tab b) True))
        → Equal
        ExpandStep
        (expand_byte False tab_size (MkExpandState c l) b)
        (MkExpandStep
          (Cons UInt8 b (Nil UInt8))
          (MkExpandState (Suc c) (bool_and l (is_blank b)))))
      (sp_not_tab : IsTrue (bool_not (is_tab expand_sp)))
      (sp_blank : IsTrue (is_blank expand_sp))
    : Equal ExpandStep
        (expand_byte False tab_size (MkExpandState c l) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState (Suc c) l)) =
  trans
    ExpandStep
    (expand_byte False tab_size (MkExpandState c l) b)
    (MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState (Suc c) (bool_and l (is_blank b))))
    (MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState (Suc c) l))
    (other (not_and_true (is_tab b) (sp_fact (λx. bool_not (is_tab x)) b sp_input sp_not_tab)))
    (cong
      Bool
      ExpandStep
      (bool_and l (is_blank b))
      l
      (λv. MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState (Suc c) v))
      (and_true_right l (is_blank b) (sp_fact is_blank b sp_input sp_blank)))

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
      (c : Nat)
      (l : Bool)
      (b : UInt8)
      (following : UInt8)
      (c_prime : Nat)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (eligible : IsTrue (bool_or all l))
      (advanced : Equal Nat (column_after tab_size (MkExpandState c l) b) c_prime)
      (stop : IsTrue (on_stop tab_size c_prime))
    : Equal
        (List UInt8)
        (l5_emissions all tab_size c l b following)
        (after_held
          all
          tab_size
          following
          (next_expand (expand_byte False tab_size (MkExpandState c l) b))) =
  let
    start = MkUnexpandState (MkExpandState c l) Zero False;
    next = next_expand (expand_byte False tab_size (MkExpandState c l) b)
  in
    trans
      (List UInt8)
      (l5_emissions all tab_size c l b following)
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
          (bool_or all l)
          (on_stop tab_size (column_after tab_size (MkExpandState c l) b))
          sp_input
          eligible
          (J
            (λx _. IsTrue (on_stop tab_size x))
            stop
            (sym Nat (column_after tab_size (MkExpandState c l) b) c_prime advanced))))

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

`canonical ca la h p` is a state whose held SPs started at the anchor column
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
    Suc j ↦ lt_nat (Suc (Suc j)) (stop_distance (effective_spacing tab_size) ca)
  }

fn canonical (ca : Nat) (la : Bool) (h : Nat) (p : Bool) : UnexpandState =
  MkUnexpandState (MkExpandState (add ca h) la) h p

fn state_held (s : UnexpandState) : Nat =
  match s {
    MkUnexpandState e h p ↦ h
  }

fn state_prev (s : UnexpandState) : Bool =
  match s {
    MkUnexpandState e h p ↦ p
  }

fn anchor_after (tab_size : Nat) (ca : Nat) (la : Bool) (step : UnexpandStep) : ExpandState =
  next_expand (expand_step False tab_size (MkExpandState ca la) (unexpand_emissions step))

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
        (column (anchor_after tab_size ca la step))
        (leading (anchor_after tab_size ca la step))
        (state_held (unexpand_state step))
        (state_prev (unexpand_state step))))
    (Equal
      ExpandStep
      (expand_step
        False
        tab_size
        (MkExpandState ca la)
        (list_append
          UInt8
          (unexpand_emissions step)
          (held_spaces (state_held (unexpand_state step)))))
      (expand_step
        False
        tab_size
        (MkExpandState ca la)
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
          (MkExpandState ca la)
          (list_append UInt8 pre (Cons UInt8 expand_sp (Nil UInt8))))
        (expand_step
          False
          tab_size
          (MkExpandState ca la)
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
        (MkExpandState ca la)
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
        (expand_step False tab_size (MkExpandState ca la) (held_spaces (Suc h)))
        (expand_step
          False
          tab_size
          (MkExpandState ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))) =
  trans
    ExpandStep
    (expand_step False tab_size (MkExpandState ca la) (held_spaces (Suc h)))
    (expand_step
      False
      tab_size
      (MkExpandState ca la)
      (list_append UInt8 (held_spaces h) (held_spaces (Suc Zero))))
    (expand_step
      False
      tab_size
      (MkExpandState ca la)
      (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8))))
    (cong
      (List UInt8)
      ExpandStep
      (held_spaces (Suc h))
      (list_append UInt8 (held_spaces h) (held_spaces (Suc Zero)))
      (λx. expand_step False tab_size (MkExpandState ca la) x)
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
          (MkUnexpandState next Zero False)) =
  (Proved,
    cong
      (List UInt8)
      ExpandStep
      (list_append
        UInt8
        (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))
        (Nil UInt8))
      (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))
      (λx.expand_step False tab_size (MkExpandState ca la) x)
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
      (run : IsTrue (lt_nat h (stop_distance (effective_spacing tab_size) ca)))
    : round_ok all tab_size ca la h b (absorb b next) =
  (Proved,
    trans
      ExpandStep
      (expand_step False tab_size (MkExpandState ca la) (Cons UInt8 b (Nil UInt8)))
      (expand_step
        False
        tab_size
        (MkExpandState ca la)
        (held_spaces (stop_distance (effective_spacing tab_size) ca)))
      (expand_step
        False
        tab_size
        (MkExpandState ca la)
        (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8))))
      (input_tab_as_spaces
        f
        tab_size
        ca
        la
        b
        (stop_distance (effective_spacing tab_size) ca)
        tab
        Refl)
      (trans
        ExpandStep
        (expand_step
          False
          tab_size
          (MkExpandState ca la)
          (held_spaces (stop_distance (effective_spacing tab_size) ca)))
        (expand_step
          False
          tab_size
          (MkExpandState ca la)
          (list_append
            UInt8
            (held_spaces h)
            (held_spaces (stop_distance (effective_spacing tab_size) (add ca h)))))
        (expand_step
          False
          tab_size
          (MkExpandState ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8))))
        (cong
          (List UInt8)
          ExpandStep
          (held_spaces (stop_distance (effective_spacing tab_size) ca))
          (list_append
            UInt8
            (held_spaces h)
            (held_spaces (stop_distance (effective_spacing tab_size) (add ca h))))
          (λx.expand_step False tab_size (MkExpandState ca la) x)
          (trans
            (List UInt8)
            (held_spaces (stop_distance (effective_spacing tab_size) ca))
            (held_spaces (add h (stop_distance (effective_spacing tab_size) (add ca h))))
            (list_append
              UInt8
              (held_spaces h)
              (held_spaces (stop_distance (effective_spacing tab_size) (add ca h))))
            (cong
              Nat
              (List UInt8)
              (stop_distance (effective_spacing tab_size) ca)
              (add h (stop_distance (effective_spacing tab_size) (add ca h)))
              held_spaces
              (sym
                Nat
                (add h (stop_distance (effective_spacing tab_size) (add ca h)))
                (stop_distance (effective_spacing tab_size) ca)
                (distance_run (effective_spacing tab_size) ca h run)))
            (sym
              (List UInt8)
              (list_append
                UInt8
                (held_spaces h)
                (held_spaces (stop_distance (effective_spacing tab_size) (add ca h))))
              (held_spaces (add h (stop_distance (effective_spacing tab_size) (add ca h))))
              (spaces_add h (stop_distance (effective_spacing tab_size) (add ca h))))))
        (ext_prefix
          tab_size
          (MkExpandState ca la)
          (held_spaces h)
          (held_spaces (stop_distance (effective_spacing tab_size) (add ca h)))
          (Cons UInt8 b (Nil UInt8))
          (MkExpandState (add ca h) la)
          (spaces_next f tab_size ca la h)
          (sym
            ExpandStep
            (expand_step
              False
              tab_size
              (MkExpandState (add ca h) la)
              (Cons UInt8 b (Nil UInt8)))
            (expand_step
              False
              tab_size
              (MkExpandState (add ca h) la)
              (held_spaces (stop_distance (effective_spacing tab_size) (add ca h))))
            (input_tab_as_spaces
              f
              tab_size
              (add ca h)
              la
              b
              (stop_distance (effective_spacing tab_size) (add ca h))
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
      (one : Equal Nat (stop_distance (effective_spacing tab_size) ca) (Suc Zero))
    : round_ok all tab_size ca la (Suc Zero) b (with_ht (absorb b next)) =
  (Proved,
    ext_append
      tab_size
      (MkExpandState ca la)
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
      (run : IsTrue (lt_nat h (stop_distance (effective_spacing tab_size) ca)))
      (reaches : IsTrue (is_one (stop_distance (effective_spacing tab_size) (add ca h))))
    : round_ok all tab_size ca la h b
        (MkUnexpandStep (Cons UInt8 unexpand_ht (Nil UInt8)) (MkUnexpandState next Zero True)) =
  (Proved,
    trans
      ExpandStep
      (expand_step False tab_size (MkExpandState ca la) (Cons UInt8 unexpand_ht (Nil UInt8)))
      (expand_step False tab_size (MkExpandState ca la) (held_spaces (Suc h)))
      (expand_step
        False
        tab_size
        (MkExpandState ca la)
        (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8))))
      (ht_as_spaces
        f
        tab_size
        ca
        la
        (Suc h)
        (trans
          Nat
          (stop_distance (effective_spacing tab_size) ca)
          (add h (stop_distance (effective_spacing tab_size) (add ca h)))
          (Suc h)
          (sym
            Nat
            (add h (stop_distance (effective_spacing tab_size) (add ca h)))
            (stop_distance (effective_spacing tab_size) ca)
            (distance_run (effective_spacing tab_size) ca h run))
          (cong
            Nat
            Nat
            (stop_distance (effective_spacing tab_size) (add ca h))
            (Suc Zero)
            (add h)
            (one_of_is_one (stop_distance (effective_spacing tab_size) (add ca h)) reaches))))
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
      → IsTrue (lt_nat (Suc h) (stop_distance (effective_spacing tab_size) ca))
      → IsTrue (held_fits tab_size all ca la (Suc h) True) =
  λh.
    match h {
      Zero ↦ λbound. and_true_r (bool_or all la) eligible;
      Suc j ↦
        λbound.
          and_true
            (bool_or all la)
            (lt_nat (Suc (Suc j)) (stop_distance (effective_spacing tab_size) ca))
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
      (run : IsTrue (lt_nat h (stop_distance (effective_spacing tab_size) ca)))
      (open : Equal Bool (is_one (stop_distance (effective_spacing tab_size) (add ca h))) False)
    : round_ok all tab_size ca la h b
        (MkUnexpandStep (Nil UInt8) (MkUnexpandState next (Suc h) True)) =
  (grow_fits
    tab_size
    all
    ca
    la
    eligible
    h
    (distance_grows (effective_spacing tab_size) ca h run open),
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
      (one : Equal Nat (stop_distance (effective_spacing tab_size) ca) (Suc Zero))
      (again : Equal Nat (stop_distance (effective_spacing tab_size) (Suc ca)) (Suc Zero))
    : round_ok all tab_size ca la
        (Suc Zero)
        b
        (MkUnexpandStep
          (Cons UInt8 unexpand_ht (Cons UInt8 unexpand_ht (Nil UInt8)))
          (MkUnexpandState next Zero True)) =
  let
    a = MkExpandState ca la;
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
            (MkExpandState (Suc ca) la)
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
      (one : Equal Nat (stop_distance (effective_spacing tab_size) ca) (Suc Zero))
    : round_ok all tab_size ca la
        (Suc Zero)
        b
        (MkUnexpandStep
          (Cons UInt8 unexpand_ht (Nil UInt8))
          (MkUnexpandState next (Suc Zero) True)) =
  let
    a = MkExpandState ca la;
    ht = Cons UInt8 unexpand_ht (Nil UInt8);
    sp = held_spaces (Suc Zero);
    as_spaces = ht_as_spaces f tab_size ca la (Suc Zero) one
  in
    (J
      (λx _.IsTrue (bool_and (bool_or all x) True))
      (and_true_r (bool_or all la) eligible)
      (sym
        Bool
        (leading (next_expand (expand_step False tab_size a ht)))
        la
        (cong
          ExpandState
          Bool
          (next_expand (expand_step False tab_size a ht))
          (MkExpandState (add ca (Suc Zero)) la)
          leading
          (trans
            ExpandState
            (next_expand (expand_step False tab_size a ht))
            (next_expand (expand_step False tab_size a sp))
            (MkExpandState (add ca (Suc Zero)) la)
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
        (on_stop tab_size (column_after tab_size (MkExpandState c la) b))
        stop)
    : Equal Bool (is_one (stop_distance (effective_spacing tab_size) c)) stop =
  trans
    Bool
    (is_one (stop_distance (effective_spacing tab_size) c))
    (on_stop tab_size (column_after tab_size (MkExpandState c la) b))
    stop
    (cong
      ExpandStep
      Bool
      (MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState (Suc c) la))
      (expand_byte False tab_size (MkExpandState c la) b)
      (λst. on_stop tab_size (column (next_expand st)))
      (sym
        ExpandStep
        (expand_byte False tab_size (MkExpandState c la) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState (Suc c) la))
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
      (run : IsTrue (lt_nat h (stop_distance (effective_spacing tab_size) ca)))
      (reaches : IsTrue (is_one (stop_distance (effective_spacing tab_size) (add ca h))))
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
      (run : IsTrue (lt_nat h (stop_distance (effective_spacing tab_size) ca)))
      (fits : IsTrue (held_fits tab_size all ca la h p))
    : (sp : Bool)
      → Equal Bool (input_sp b) sp
      → (tab : Bool)
      → Equal Bool (is_tab b) tab
      → (eligible : Bool)
      → Equal Bool (bool_or all la) eligible
      → (stop : Bool)
      → Equal Bool
        (on_stop tab_size (column_after tab_size (MkExpandState (add ca h) la) b))
        stop
      → round_ok all tab_size ca la h b
        (unexpand_rule
          b
          (next_expand (expand_byte False tab_size (MkExpandState (add ca h) la) b))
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
                                  (expand_byte False tab_size (MkExpandState (add ca h) la) b))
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
                                  (expand_byte False tab_size (MkExpandState (add ca h) la) b))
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
                              (expand_byte False tab_size (MkExpandState (add ca h) la) b))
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
                                  (expand_byte False tab_size (MkExpandState (add ca h) la) b))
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
                                  (expand_byte False tab_size (MkExpandState (add ca h) la) b))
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
                              (expand_byte False tab_size (MkExpandState (add ca h) la) b))
            }
    }

theorem round_single
      (f : Classifiers)
      (all : Bool)
      (tab_size : Nat)
      (ca : Nat)
      (la : Bool)
      (b : UInt8)
      (one : Equal Nat (stop_distance (effective_spacing tab_size) ca) (Suc Zero))
      (eligible_now : IsTrue (bool_or all la))
    : (sp : Bool)
      → Equal Bool (input_sp b) sp
      → (tab : Bool)
      → Equal Bool (is_tab b) tab
      → (eligible : Bool)
      → Equal Bool (bool_or all la) eligible
      → (stop : Bool)
      → Equal Bool
        (on_stop tab_size (column_after tab_size (MkExpandState (add ca (Suc Zero)) la) b))
        stop
      → round_ok all tab_size ca la
        (Suc Zero)
        b
        (unexpand_rule
          b
          (next_expand (expand_byte False tab_size (MkExpandState (add ca (Suc Zero)) la) b))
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
                                    (MkExpandState (add ca (Suc Zero)) la)
                                    b))
                                es
                                one
                                (one_of_is_one
                                  (stop_distance (effective_spacing tab_size) (Suc ca))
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
                                    (MkExpandState (add ca (Suc Zero)) la)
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
                                    (MkExpandState (add ca (Suc Zero)) la)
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
                                (MkExpandState (add ca (Suc Zero)) la)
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
      → Equal Bool (is_one (stop_distance (effective_spacing tab_size) ca)) single
      → round_ok all tab_size ca la
        (Suc Zero)
        b
        (unexpand_rule
          b
          (next_expand (expand_byte False tab_size (MkExpandState (add ca (Suc Zero)) la) b))
          (Suc Zero)
          True
          (input_sp b)
          (is_tab b)
          (bool_or all la)
          single
          (on_stop tab_size (column_after tab_size (MkExpandState (add ca (Suc Zero)) la) b))) =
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
            (one_of_is_one (stop_distance (effective_spacing tab_size) ca) is_single)
            eligible_now
            (input_sp b)
            Refl
            (is_tab b)
            Refl
            (bool_or all la)
            Refl
            (on_stop tab_size (column_after tab_size (MkExpandState (add ca (Suc Zero)) la) b))
            Refl;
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
              (stop_distance (effective_spacing tab_size) ca)
              (spacing_distance_positive tab_size ca)
              not_single)
            (and_true_r (bool_or all la) eligible_now)
            (input_sp b)
            Refl
            (is_tab b)
            Refl
            (bool_or all la)
            Refl
            (on_stop tab_size (column_after tab_size (MkExpandState (add ca (Suc Zero)) la) b))
            Refl
    }

theorem more_case
      (f : Classifiers) (all : Bool) (tab_size : Nat) (ca : Nat) (la : Bool) (b : UInt8)
    : (k : Nat)
      → IsTrue (held_fits tab_size all ca la (Suc k) True)
      → round_ok all tab_size ca la
        (Suc k)
        b
        (unexpand_byte all tab_size (canonical ca la (Suc k) True) b) =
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
            (is_one (stop_distance (effective_spacing tab_size) ca))
            Refl;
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
              (lt_nat (Suc (Suc j)) (stop_distance (effective_spacing tab_size) ca))
              fits)
            fits
            (input_sp b)
            Refl
            (is_tab b)
            Refl
            (bool_or all la)
            Refl
            (on_stop
              tab_size
              (column_after tab_size (MkExpandState (add ca (Suc (Suc j))) la) b))
            Refl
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
      → round_ok all tab_size ca la h b (unexpand_byte all tab_size (canonical ca la h p) b) =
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
            (on_stop tab_size (column_after tab_size (MkExpandState (add ca Zero) la) b))
            Refl;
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
      (e : ExpandState)
    : Equal ExpandState e (MkExpandState (column e) (leading e)) =
  match e {
    MkExpandState c l ↦ Refl
  }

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
          (MkExpandState ca la)
          (list_append
            UInt8
            (unexpand_emissions (unexpand_byte all tab_size (canonical ca la h p) b))
            (held_spaces
              (state_held
                (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b))))))
        (expand_step
          False
          tab_size
          (MkExpandState ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))))
    : Equal UnexpandState
        (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b))
        (canonical
          (column
            (anchor_after tab_size ca la (unexpand_byte all tab_size (canonical ca la h p) b)))
          (leading
            (anchor_after tab_size ca la (unexpand_byte all tab_size (canonical ca la h p) b)))
          (state_held (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b)))
          (state_prev (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b)))) =
  trans
    UnexpandState
    (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b))
    (MkUnexpandState
      (state_column (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b)))
      (state_held (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b)))
      (state_prev (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b))))
    (canonical
      (column
        (anchor_after tab_size ca la (unexpand_byte all tab_size (canonical ca la h p) b)))
      (leading
        (anchor_after tab_size ca la (unexpand_byte all tab_size (canonical ca la h p) b)))
      (state_held (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b)))
      (state_prev (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b))))
    (ustate_eta (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b)))
    (cong
      ExpandState
      UnexpandState
      (state_column (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b)))
      (MkExpandState
        (add
          (column
            (anchor_after tab_size ca la (unexpand_byte all tab_size (canonical ca la h p) b)))
          (state_held (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b))))
        (leading
          (anchor_after tab_size ca la (unexpand_byte all tab_size (canonical ca la h p) b))))
      (λe.
        MkUnexpandState
          e
          (state_held (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b)))
          (state_prev (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b))))
      (trans
        ExpandState
        (state_column (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b)))
        (next_expand (expand_byte False tab_size (MkExpandState (add ca h) la) b))
        (MkExpandState
          (add
            (column
              (anchor_after
                tab_size
                ca
                la
                (unexpand_byte all tab_size (canonical ca la h p) b)))
            (state_held (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b))))
          (leading
            (anchor_after tab_size ca la (unexpand_byte all tab_size (canonical ca la h p) b))))
        (byte_column all tab_size (canonical ca la h p) b)
        (reached_column
          f
          tab_size
          ca
          la
          h
          b
          (unexpand_emissions (unexpand_byte all tab_size (canonical ca la h p) b))
          (state_held (unexpand_state (unexpand_byte all tab_size (canonical ca la h p) b)))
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
          (MkExpandState ca la)
          (list_append UInt8 emitted (held_spaces held)))
        (expand_step
          False
          tab_size
          (MkExpandState ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))))
    : Equal ExpandState
        (next_expand (expand_byte False tab_size (MkExpandState (add ca h) la) b))
        (MkExpandState
          (add
            (column (next_expand (expand_step False tab_size (MkExpandState ca la) emitted)))
            held)
          (leading (next_expand (expand_step False tab_size (MkExpandState ca la) emitted)))) =
  trans
    ExpandState
    (next_expand (expand_byte False tab_size (MkExpandState (add ca h) la) b))
    (next_expand
      (expand_step
        False
        tab_size
        (MkExpandState ca la)
        (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))))
    (MkExpandState
      (add
        (column (next_expand (expand_step False tab_size (MkExpandState ca la) emitted)))
        held)
      (leading (next_expand (expand_step False tab_size (MkExpandState ca la) emitted))))
    (sym
      ExpandState
      (next_expand
        (expand_step
          False
          tab_size
          (MkExpandState ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))))
      (next_expand (expand_byte False tab_size (MkExpandState (add ca h) la) b))
      (trans
        ExpandState
        (next_expand
          (expand_step
            False
            tab_size
            (MkExpandState ca la)
            (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))))
        (next_expand
          (expand_step
            False
            tab_size
            (next_expand (expand_step False tab_size (MkExpandState ca la) (held_spaces h)))
            (Cons UInt8 b (Nil UInt8))))
        (next_expand (expand_byte False tab_size (MkExpandState (add ca h) la) b))
        (joined_next tab_size (MkExpandState ca la) (held_spaces h) (Cons UInt8 b (Nil UInt8)))
        (trans
          ExpandState
          (next_expand
            (expand_step
              False
              tab_size
              (next_expand (expand_step False tab_size (MkExpandState ca la) (held_spaces h)))
              (Cons UInt8 b (Nil UInt8))))
          (next_expand
            (expand_step
              False
              tab_size
              (MkExpandState (add ca h) la)
              (Cons UInt8 b (Nil UInt8))))
          (next_expand (expand_byte False tab_size (MkExpandState (add ca h) la) b))
          (cong
            ExpandState
            ExpandState
            (next_expand (expand_step False tab_size (MkExpandState ca la) (held_spaces h)))
            (MkExpandState (add ca h) la)
            (λe. next_expand (expand_step False tab_size e (Cons UInt8 b (Nil UInt8))))
            (spaces_next f tab_size ca la h))
          (expand_from_next
            tab_size
            (Nil UInt8)
            (expand_byte False tab_size (MkExpandState (add ca h) la) b)))))
    (trans
      ExpandState
      (next_expand
        (expand_step
          False
          tab_size
          (MkExpandState ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8)))))
      (next_expand
        (expand_step
          False
          tab_size
          (MkExpandState ca la)
          (list_append UInt8 emitted (held_spaces held))))
      (MkExpandState
        (add
          (column (next_expand (expand_step False tab_size (MkExpandState ca la) emitted)))
          held)
        (leading (next_expand (expand_step False tab_size (MkExpandState ca la) emitted))))
      (cong
        ExpandStep
        ExpandState
        (expand_step
          False
          tab_size
          (MkExpandState ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8))))
        (expand_step
          False
          tab_size
          (MkExpandState ca la)
          (list_append UInt8 emitted (held_spaces held)))
        next_expand
        (sym
          ExpandStep
          (expand_step
            False
            tab_size
            (MkExpandState ca la)
            (list_append UInt8 emitted (held_spaces held)))
          (expand_step
            False
            tab_size
            (MkExpandState ca la)
            (list_append UInt8 (held_spaces h) (Cons UInt8 b (Nil UInt8))))
          round))
      (trans
        ExpandState
        (next_expand
          (expand_step
            False
            tab_size
            (MkExpandState ca la)
            (list_append UInt8 emitted (held_spaces held))))
        (next_expand
          (expand_step
            False
            tab_size
            (next_expand (expand_step False tab_size (MkExpandState ca la) emitted))
            (held_spaces held)))
        (MkExpandState
          (add
            (column (next_expand (expand_step False tab_size (MkExpandState ca la) emitted)))
            held)
          (leading (next_expand (expand_step False tab_size (MkExpandState ca la) emitted))))
        (joined_next tab_size (MkExpandState ca la) emitted (held_spaces held))
        (trans
          ExpandState
          (next_expand
            (expand_step
              False
              tab_size
              (next_expand (expand_step False tab_size (MkExpandState ca la) emitted))
              (held_spaces held)))
          (next_expand
            (expand_step
              False
              tab_size
              (MkExpandState
                (column
                  (next_expand (expand_step False tab_size (MkExpandState ca la) emitted)))
                (leading
                  (next_expand (expand_step False tab_size (MkExpandState ca la) emitted))))
              (held_spaces held)))
          (MkExpandState
            (add
              (column (next_expand (expand_step False tab_size (MkExpandState ca la) emitted)))
              held)
            (leading (next_expand (expand_step False tab_size (MkExpandState ca la) emitted))))
          (cong
            ExpandState
            ExpandState
            (next_expand (expand_step False tab_size (MkExpandState ca la) emitted))
            (MkExpandState
              (column (next_expand (expand_step False tab_size (MkExpandState ca la) emitted)))
              (leading
                (next_expand (expand_step False tab_size (MkExpandState ca la) emitted))))
            (λe. next_expand (expand_step False tab_size e (held_spaces held)))
            (estate_eta
              (next_expand (expand_step False tab_size (MkExpandState ca la) emitted))))
          (spaces_next
            f
            tab_size
            (column (next_expand (expand_step False tab_size (MkExpandState ca la) emitted)))
            (leading (next_expand (expand_step False tab_size (MkExpandState ca la) emitted)))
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
          (MkExpandState ca la)
          (flushed (unexpand_step all tab_size (canonical ca la h p) xs)))
        (expand_step
          False
          tab_size
          (MkExpandState ca la)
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
                  (λx. expand_step False tab_size (MkExpandState ca la) x)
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
          (MkExpandState ca1 la1)
          (flushed (unexpand_step all tab_size (canonical ca1 la1 h1 p1) rest)))
        (expand_step
          False
          tab_size
          (MkExpandState ca1 la1)
          (list_append UInt8 (held_spaces h1) rest)))
      (step_ok : round_ok
        all
        tab_size
        ca
        la
        h
        b
        (unexpand_byte all tab_size (canonical ca la h p) b))
    : Equal ExpandStep
        (expand_step
          False
          tab_size
          (MkExpandState ca la)
          (flushed (unexpand_step all tab_size (canonical ca la h p) (Cons UInt8 b rest))))
        (expand_step
          False
          tab_size
          (MkExpandState ca la)
          (list_append UInt8 (held_spaces h) (Cons UInt8 b rest))) =
  let
    a = MkExpandState ca la;
    step = unexpand_byte all tab_size (canonical ca la h p) b;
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
          (MkExpandState (column anchor) (leading anchor))
          (estate_eta anchor)
          (J
            (λs _.
              Equal
                ExpandStep
                (expand_step
                  False
                  tab_size
                  (MkExpandState (column anchor) (leading anchor))
                  (flushed (unexpand_step all tab_size s rest)))
                (expand_step
                  False
                  tab_size
                  (MkExpandState (column anchor) (leading anchor))
                  (list_append UInt8 (held_spaces held) rest)))
            (ih (column anchor) (leading anchor) held (state_prev after) step_ok.1)
            (sym
              UnexpandState
              after
              (canonical (column anchor) (leading anchor) held (state_prev after))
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

theorem one_le_spacing
      (tab_size : Nat)
    : IsTrue (leq_nat (Suc Zero) (effective_spacing tab_size)) =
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
      → Equal Nat (stop_distance (effective_spacing tab_size) c) d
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
                (stop_distance (effective_spacing tab_size) (add c g))
                (Suc Zero)
                (left_cancel_one
                  g
                  (stop_distance (effective_spacing tab_size) (add c g))
                  (trans
                    Nat
                    (add g (stop_distance (effective_spacing tab_size) (add c g)))
                    (stop_distance (effective_spacing tab_size) c)
                    (Suc g)
                    (distance_run
                      (effective_spacing tab_size)
                      c
                      g
                      (J
                        (λx _. IsTrue (lt_nat g x))
                        ((proof self_suc for lt_nat) g)
                        (sym Nat (stop_distance (effective_spacing tab_size) c) (Suc g) gap)))
                    gap)))
    }

theorem stop_after_gap
      (tab_size : Nat) (c : Nat)
    : IsTrue (on_stop tab_size (add c (stop_distance (effective_spacing tab_size) c))) =
  gap_stop
    tab_size
    c
    (stop_distance (effective_spacing tab_size) c)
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
    : IsTrue
        (leq_nat (stop_distance (effective_spacing tab_size) c) (effective_spacing tab_size)) =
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
      → IsTrue
        (lt_nat (stop_distance (effective_spacing tab_size) c) (effective_spacing tab_size)) =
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
              (add (Suc (Suc j)) (stop_distance (effective_spacing tab_size) c))
              (effective_spacing tab_size))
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
            (leq_nat (Suc (Suc j)) (stop_distance (effective_spacing tab_size) c))
      }
  }

fn on_ok (tab_size : Nat) (all : Bool) (s : UnexpandState) : Bool =
  match s {
    MkUnexpandState e h p ↦
      bool_and
        (leq_nat h (effective_spacing tab_size))
        (bool_or (on_fits tab_size (column e) h) (bool_not (bool_or all (leading e))))
  }

fn back_ok (tab_size : Nat) (all : Bool) (s : UnexpandState) : Bool =
  match s {
    MkUnexpandState e h p ↦
      bool_and
        (leq_nat h (effective_spacing tab_size))
        (bool_or (back_fits tab_size (column e) h) (bool_not (bool_or all (leading e))))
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

theorem column_of
      (tab_size : Nat)
      (e : ExpandState)
      (b : UInt8)
      (emitted : List UInt8)
      (c2 : Nat)
      (l2 : Bool)
      (step : Equal
        ExpandStep
        (expand_byte False tab_size e b)
        (MkExpandStep emitted (MkExpandState c2 l2)))
    : Equal Nat (column_after tab_size e b) c2 =
  cong
    ExpandStep
    Nat
    (expand_byte False tab_size e b)
    (MkExpandStep emitted (MkExpandState c2 l2))
    (λst. column (next_expand st))
    step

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
      (l : Bool)
      (b : UInt8)
      (h : Nat)
      (p : Bool)
      (stops : IsTrue
        (input_sp b)
        → IsTrue
        (on_stop tab_size (column_after tab_size (MkExpandState c l) b)))
      (ok : IsTrue (leq_nat h (Suc Zero)))
    : (sp : Bool)
      → Equal Bool (input_sp b) sp
      → (tab : Bool)
      → (eligible : Bool)
      → (single : Bool)
      → (stop : Bool)
      → Equal Bool (on_stop tab_size (column_after tab_size (MkExpandState c l) b)) stop
      → IsTrue
        (small_ok
          (unexpand_state
            (unexpand_rule
              b
              (next_expand (expand_byte False tab_size (MkExpandState c l) b))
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
                                      (column_after tab_size (MkExpandState c l) b))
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
      → Equal Bool (held_single tab_size c h) False
      → Equal Bool (is_one (stop_distance (effective_spacing tab_size) c)) False
      → IsTrue
        (bool_and
          (leq_nat (Suc h) (effective_spacing tab_size))
          (on_fits tab_size (Suc c) (Suc h))) =
  λh.
    match h {
      Zero ↦
        λfits.
          λnot_single.
            λopen.
              and_true_r
                (leq_nat (Suc Zero) (effective_spacing tab_size))
                (one_le_spacing tab_size);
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
                      (effective_spacing tab_size)
                      (Suc Zero)
                      (stop_distance (effective_spacing tab_size) c)
                      (effective_spacing tab_size)
                      open
                      (spacing_distance_positive tab_size c)
                      (suc_below
                        (stop_distance (effective_spacing tab_size) c)
                        (effective_spacing tab_size)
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
                      (effective_spacing tab_size)
                      (Suc (Suc j))
                      (stop_distance (effective_spacing tab_size) c)
                      (effective_spacing tab_size)
                      open
                      (spacing_distance_positive tab_size c)
                      (and_right
                        (bool_not (on_stop tab_size c))
                        (leq_nat
                          (add (Suc (Suc j)) (stop_distance (effective_spacing tab_size) c))
                          (effective_spacing tab_size))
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
          (add (Suc (Suc Zero)) (stop_distance (effective_spacing tab_size) (Suc c)))
          (effective_spacing tab_size)))
      (open : Equal Bool (is_one (stop_distance (effective_spacing tab_size) c)) False)
    : IsTrue
        (bool_and
          (leq_nat (Suc (Suc Zero)) (effective_spacing tab_size))
          (on_fits tab_size (Suc c) (Suc (Suc Zero)))) =
  on_more tab_size c (Suc Zero) le open

theorem on_more
      (tab_size : Nat)
      (c : Nat)
      (h : Nat)
      (le : IsTrue
        (leq_nat
          (add (Suc h) (stop_distance (effective_spacing tab_size) (Suc c)))
          (effective_spacing tab_size)))
      (open : Equal Bool (is_one (stop_distance (effective_spacing tab_size) c)) False)
    : IsTrue
        (bool_and
          (leq_nat (Suc h) (effective_spacing tab_size))
          (on_fits tab_size (Suc c) (Suc h))) =
  and_true
    (leq_nat (Suc h) (effective_spacing tab_size))
    (on_fits tab_size (Suc c) (Suc h))
    ((proof trans for leq_nat)
      (Suc h)
      (add (Suc h) (stop_distance (effective_spacing tab_size) (Suc c)))
      (effective_spacing tab_size)
      (leq_nat_add_left_bound (Suc h) (stop_distance (effective_spacing tab_size) (Suc c)))
      le)
    (on_fits_more tab_size c h le open)

theorem on_fits_more
      (tab_size : Nat) (c : Nat)
    : (h : Nat)
      → IsTrue
        (leq_nat
          (add (Suc h) (stop_distance (effective_spacing tab_size) (Suc c)))
          (effective_spacing tab_size))
      → Equal Bool (is_one (stop_distance (effective_spacing tab_size) c)) False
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
                (add (Suc (Suc j)) (stop_distance (effective_spacing tab_size) (Suc c)))
                (effective_spacing tab_size))
              (not_of_false (is_one (stop_distance (effective_spacing tab_size) c)) open)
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
      (l : Bool)
      (b : UInt8)
      (h : Nat)
      (p : Bool)
      (on_step : IsTrue
        (input_sp b)
        → Equal
        ExpandStep
        (expand_byte False tab_size (MkExpandState c l) b)
        (MkExpandStep
          (Cons UInt8 b (Nil UInt8))
          (MkExpandState (Suc c) (bool_and l (is_blank b)))))
      (ok : IsTrue (on_ok tab_size all (MkUnexpandState (MkExpandState c l) h p)))
    : (sp : Bool)
      → Equal Bool (input_sp b) sp
      → (tab : Bool)
      → Equal Bool (is_tab b) tab
      → (eligible : Bool)
      → Equal Bool (bool_or all l) eligible
      → (single : Bool)
      → Equal Bool (held_single tab_size c h) single
      → (stop : Bool)
      → Equal Bool (on_stop tab_size (column_after tab_size (MkExpandState c l) b)) stop
      → IsTrue
        (on_ok
          tab_size
          all
          (unexpand_state
            (unexpand_rule
              b
              (next_expand (expand_byte False tab_size (MkExpandState c l) b))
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
                                        (leq_nat (Suc Zero) (effective_spacing tab_size))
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
                                            (leq_nat (Suc Zero) (effective_spacing tab_size))
                                            (one_le_spacing tab_size)
                                      };
                                  False ↦
                                    λest.
                                      J
                                        (λx _.
                                          IsTrue
                                            (on_ok
                                              tab_size
                                              all
                                              (MkUnexpandState x (Suc h) True)))
                                        (and_or_left
                                          (leq_nat (Suc h) (effective_spacing tab_size))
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
                                              (leq_nat h (effective_spacing tab_size))
                                              ok
                                              ee)
                                            esg
                                            (stop_at
                                              tab_size
                                              (MkExpandState c l)
                                              b
                                              (Suc c)
                                              False
                                              (column_of
                                                tab_size
                                                (MkExpandState c l)
                                                b
                                                (Cons UInt8 b (Nil UInt8))
                                                (Suc c)
                                                (bool_and l (is_blank b))
                                                (on_step es))
                                              est)))
                                        (sym
                                          ExpandState
                                          (next_expand
                                            (expand_byte False tab_size (MkExpandState c l) b))
                                          (MkExpandState (Suc c) (bool_and l (is_blank b)))
                                          (next_of
                                            tab_size
                                            (MkExpandState c l)
                                            b
                                            (Cons UInt8 b (Nil UInt8))
                                            (MkExpandState (Suc c) (bool_and l (is_blank b)))
                                            (on_step es)))
                                }
                        };
                  False ↦
                    λee.
                      λsingle.
                        λesg.
                          λstop.
                            λest.
                              J
                                (λx _. IsTrue (on_ok tab_size all (MkUnexpandState x h True)))
                                (and_true
                                  (leq_nat h (effective_spacing tab_size))
                                  (bool_or
                                    (on_fits tab_size (Suc c) h)
                                    (bool_not (bool_or all (bool_and l (is_blank b)))))
                                  (and_left
                                    (leq_nat h (effective_spacing tab_size))
                                    (bool_or (on_fits tab_size c h) (bool_not (bool_or all l)))
                                    ok)
                                  (or_right
                                    (on_fits tab_size (Suc c) h)
                                    (bool_not (bool_or all (bool_and l (is_blank b))))
                                    (inel_and all l (is_blank b) ee)))
                                (sym
                                  ExpandState
                                  (next_expand
                                    (expand_byte False tab_size (MkExpandState c l) b))
                                  (MkExpandState (Suc c) (bool_and l (is_blank b)))
                                  (next_of
                                    tab_size
                                    (MkExpandState c l)
                                    b
                                    (Cons UInt8 b (Nil UInt8))
                                    (MkExpandState (Suc c) (bool_and l (is_blank b)))
                                    (on_step es)))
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
                                        (add c (stop_distance (effective_spacing tab_size) c))
                                        h)
                                      et
                                      ok
                                      ee)
                                    (sym
                                      ExpandState
                                      (next_expand
                                        (expand_byte False tab_size (MkExpandState c l) b))
                                      (MkExpandState
                                        (add c (stop_distance (effective_spacing tab_size) c))
                                        l)
                                      (next_of
                                        tab_size
                                        (MkExpandState c l)
                                        b
                                        (held_spaces
                                          (stop_distance (effective_spacing tab_size) c))
                                        (MkExpandState
                                          (add c (stop_distance (effective_spacing tab_size) c))
                                          l)
                                        (ht_step
                                          tab_size
                                          c
                                          l
                                          b
                                          et
                                          (tab_not_newline b et)
                                          (tab_not_backspace b et))))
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
          (leq_nat h (effective_spacing tab_size))
          (bool_or fits_before (bool_not (bool_or all l)))))
      (ineligible : Equal Bool (bool_or all l) False)
    : IsTrue
        (bool_and
          (leq_nat h (effective_spacing tab_size))
          (bool_or fits_after (bool_not (bool_or all l)))) =
  and_true
    (leq_nat h (effective_spacing tab_size))
    (bool_or fits_after (bool_not (bool_or all l)))
    (and_left
      (leq_nat h (effective_spacing tab_size))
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
      (le : IsTrue (leq_nat (Suc (Suc j)) (stop_distance (effective_spacing tab_size) y)))
      (open : Equal Bool (on_stop tab_size y) False)
    : IsTrue
        (bool_and
          (leq_nat (Suc (Suc j)) (effective_spacing tab_size))
          (back_fits tab_size y (Suc (Suc j)))) =
  and_true
    (leq_nat (Suc (Suc j)) (effective_spacing tab_size))
    (back_fits tab_size y (Suc (Suc j)))
    ((proof trans for leq_nat)
      (Suc (Suc j))
      (stop_distance (effective_spacing tab_size) y)
      (effective_spacing tab_size)
      le
      (spacing_distance_bound tab_size y))
    (and_true
      (bool_not (on_stop tab_size y))
      (leq_nat (Suc (Suc j)) (stop_distance (effective_spacing tab_size) y))
      (not_of_false (on_stop tab_size y) open)
      le)

theorem back_two
      (tab_size : Nat)
    : (c : Nat)
      → Equal Bool (held_single tab_size c (Suc Zero)) False
      → Equal Bool (on_stop tab_size (sub c (Suc Zero))) False
      → IsTrue
        (bool_and
          (leq_nat (Suc (Suc Zero)) (effective_spacing tab_size))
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
                (stop_distance (effective_spacing tab_size) y)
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
          (leq_nat (Suc (Suc (Suc j))) (effective_spacing tab_size))
          (back_fits tab_size (sub c (Suc Zero)) (Suc (Suc (Suc j))))) =
  λc.
    match c {
      Zero ↦
        λfits.
          λopen.
            absurd
              (and_left
                (bool_not (on_stop tab_size Zero))
                (leq_nat (Suc (Suc j)) (stop_distance (effective_spacing tab_size) Zero))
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
                  (leq_nat (Suc (Suc j)) (stop_distance (effective_spacing tab_size) (Suc y)))
                  fits)
                (sym
                  Nat
                  (stop_distance (effective_spacing tab_size) y)
                  (Suc
                    (distance_after
                      (effective_spacing tab_size)
                      (stop_distance (effective_spacing tab_size) y)))
                  (after_back
                    (effective_spacing tab_size)
                    (stop_distance (effective_spacing tab_size) y)
                    (spacing_distance_positive tab_size y)
                    (false_of_not
                      (is_one (stop_distance (effective_spacing tab_size) y))
                      (and_left
                        (bool_not (on_stop tab_size (Suc y)))
                        (leq_nat
                          (Suc (Suc j))
                          (stop_distance (effective_spacing tab_size) (Suc y)))
                        fits)))))
              open
    }

theorem back_grow
      (tab_size : Nat) (c : Nat)
    : (h : Nat)
      → IsTrue (back_fits tab_size c h)
      → Equal Bool (held_single tab_size c h) False
      → Equal Bool (on_stop tab_size (sub c (Suc Zero))) False
      → IsTrue
        (bool_and
          (leq_nat (Suc h) (effective_spacing tab_size))
          (back_fits tab_size (sub c (Suc Zero)) (Suc h))) =
  λh.
    match h {
      Zero ↦
        λfits.
          λnot_single.
            λopen.
              and_true_r
                (leq_nat (Suc Zero) (effective_spacing tab_size))
                (one_le_spacing tab_size);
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
      (l : Bool)
      (b : UInt8)
      (h : Nat)
      (p : Bool)
      (back_step : IsTrue
        (input_sp b)
        → Equal
        ExpandStep
        (expand_byte False tab_size (MkExpandState c l) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState (sub c (Suc Zero)) False)))
      (ok : IsTrue (back_ok tab_size all (MkUnexpandState (MkExpandState c l) h p)))
    : (sp : Bool)
      → Equal Bool (input_sp b) sp
      → (tab : Bool)
      → Equal Bool (is_tab b) tab
      → (eligible : Bool)
      → Equal Bool (bool_or all l) eligible
      → (single : Bool)
      → Equal Bool (held_single tab_size c h) single
      → (stop : Bool)
      → Equal Bool (on_stop tab_size (column_after tab_size (MkExpandState c l) b)) stop
      → IsTrue
        (back_ok
          tab_size
          all
          (unexpand_state
            (unexpand_rule
              b
              (next_expand (expand_byte False tab_size (MkExpandState c l) b))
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
                                        (leq_nat (Suc Zero) (effective_spacing tab_size))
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
                                            (leq_nat (Suc Zero) (effective_spacing tab_size))
                                            (one_le_spacing tab_size)
                                      };
                                  False ↦
                                    λest.
                                      J
                                        (λx _.
                                          IsTrue
                                            (back_ok
                                              tab_size
                                              all
                                              (MkUnexpandState x (Suc h) True)))
                                        (and_or_left
                                          (leq_nat (Suc h) (effective_spacing tab_size))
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
                                              (leq_nat h (effective_spacing tab_size))
                                              ok
                                              ee)
                                            esg
                                            (stop_at
                                              tab_size
                                              (MkExpandState c l)
                                              b
                                              (sub c (Suc Zero))
                                              False
                                              (column_of
                                                tab_size
                                                (MkExpandState c l)
                                                b
                                                (Cons UInt8 b (Nil UInt8))
                                                (sub c (Suc Zero))
                                                False
                                                (back_step es))
                                              est)))
                                        (sym
                                          ExpandState
                                          (next_expand
                                            (expand_byte False tab_size (MkExpandState c l) b))
                                          (MkExpandState (sub c (Suc Zero)) False)
                                          (next_of
                                            tab_size
                                            (MkExpandState c l)
                                            b
                                            (Cons UInt8 b (Nil UInt8))
                                            (MkExpandState (sub c (Suc Zero)) False)
                                            (back_step es)))
                                }
                        };
                  False ↦
                    λee.
                      λsingle.
                        λesg.
                          λstop.
                            λest.
                              J
                                (λx _. IsTrue (back_ok tab_size all (MkUnexpandState x h True)))
                                (and_true
                                  (leq_nat h (effective_spacing tab_size))
                                  (bool_or
                                    (back_fits tab_size (sub c (Suc Zero)) h)
                                    (bool_not (bool_or all False)))
                                  (and_left
                                    (leq_nat h (effective_spacing tab_size))
                                    (bool_or
                                      (back_fits tab_size c h)
                                      (bool_not (bool_or all l)))
                                    ok)
                                  (or_right
                                    (back_fits tab_size (sub c (Suc Zero)) h)
                                    (bool_not (bool_or all False))
                                    (inel_false all l ee)))
                                (sym
                                  ExpandState
                                  (next_expand
                                    (expand_byte False tab_size (MkExpandState c l) b))
                                  (MkExpandState (sub c (Suc Zero)) False)
                                  (next_of
                                    tab_size
                                    (MkExpandState c l)
                                    b
                                    (Cons UInt8 b (Nil UInt8))
                                    (MkExpandState (sub c (Suc Zero)) False)
                                    (back_step es)))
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
                                        (add c (stop_distance (effective_spacing tab_size) c))
                                        h)
                                      et
                                      ok
                                      ee)
                                    (sym
                                      ExpandState
                                      (next_expand
                                        (expand_byte False tab_size (MkExpandState c l) b))
                                      (MkExpandState
                                        (add c (stop_distance (effective_spacing tab_size) c))
                                        l)
                                      (next_of
                                        tab_size
                                        (MkExpandState c l)
                                        b
                                        (held_spaces
                                          (stop_distance (effective_spacing tab_size) c))
                                        (MkExpandState
                                          (add c (stop_distance (effective_spacing tab_size) c))
                                          l)
                                        (ht_step
                                          tab_size
                                          c
                                          l
                                          b
                                          et
                                          (tab_not_newline b et)
                                          (tab_not_backspace b et))))
                    };
              False ↦ λet. λeligible. λee. λsingle. λesg. λstop. λest. Proved
            }
    }

theorem reset_stops
      (sp_newline : IsTrue (is_newline expand_sp))
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (b : UInt8)
      (sp_input : IsTrue (input_sp b))
    : IsTrue (on_stop tab_size (column_after tab_size (MkExpandState c l) b)) =
  J
    (λx _. IsTrue (on_stop tab_size (column (next_expand x))))
    Proved
    (sym
      ExpandStep
      (expand_byte False tab_size (MkExpandState c l) b)
      (MkExpandStep (Cons UInt8 b (Nil UInt8)) expand_start)
      (expand_newline
        False
        tab_size
        (MkExpandState c l)
        b
        (sp_fact is_newline b sp_input sp_newline)
        (newline_not_backspace b (sp_fact is_newline b sp_input sp_newline))
        (newline_not_tab b (sp_fact is_newline b sp_input sp_newline))))

theorem tab_stops
      (sp_tab : IsTrue (is_tab expand_sp))
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (b : UInt8)
      (sp_input : IsTrue (input_sp b))
    : IsTrue (on_stop tab_size (column_after tab_size (MkExpandState c l) b)) =
  J
    (λx _. IsTrue (on_stop tab_size (column (next_expand x))))
    (stop_after_gap tab_size c)
    (sym
      ExpandStep
      (expand_byte False tab_size (MkExpandState c l) b)
      (MkExpandStep
        (held_spaces (stop_distance (effective_spacing tab_size) c))
        (MkExpandState (add c (stop_distance (effective_spacing tab_size) c)) l))
      (ht_step
        tab_size
        c
        l
        b
        (sp_fact is_tab b sp_input sp_tab)
        (tab_not_newline b (sp_fact is_tab b sp_input sp_tab))
        (tab_not_backspace b (sp_fact is_tab b sp_input sp_tab))))

theorem keep_small
      (all : Bool)
      (tab_size : Nat)
      (stops : (c : Nat)
        → (l : Bool)
        → (b : UInt8)
        → IsTrue
        (input_sp b)
        → IsTrue
        (on_stop tab_size (column_after tab_size (MkExpandState c l) b)))
    : (s : UnexpandState)
      → (b : UInt8)
      → IsTrue (small_ok s)
      → IsTrue (small_ok (unexpand_state (unexpand_byte all tab_size s b))) =
  λs.
    match s {
      MkUnexpandState e h p ↦
        match e {
          MkExpandState c l ↦
            λb.
              λok.
                small_rule
                  tab_size
                  c
                  l
                  b
                  h
                  p
                  (stops c l b)
                  ok
                  (input_sp b)
                  Refl
                  (is_tab b)
                  (bool_or all l)
                  (held_single tab_size c h)
                  (on_stop tab_size (column_after tab_size (MkExpandState c l) b))
                  Refl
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
      → IsTrue (on_ok tab_size all s)
      → IsTrue (on_ok tab_size all (unexpand_state (unexpand_byte all tab_size s b))) =
  λs.
    match s {
      MkUnexpandState e h p ↦
        match e {
          MkExpandState c l ↦
            λb.
              λok.
                on_rule
                  all
                  tab_size
                  c
                  l
                  b
                  h
                  p
                  (λsp_input.
                    expand_other
                      False
                      tab_size
                      c
                      l
                      b
                      (sp_fact (λx. bool_not (is_newline x)) b sp_input sp_not_newline)
                      (sp_fact (λx. bool_not (is_backspace x)) b sp_input sp_not_backspace)
                      (not_and_true
                        (is_tab b)
                        (sp_fact (λx. bool_not (is_tab x)) b sp_input sp_not_tab)))
                  ok
                  (input_sp b)
                  Refl
                  (is_tab b)
                  Refl
                  (bool_or all l)
                  Refl
                  (held_single tab_size c h)
                  Refl
                  (on_stop tab_size (column_after tab_size (MkExpandState c l) b))
                  Refl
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
      → IsTrue (back_ok tab_size all s)
      → IsTrue (back_ok tab_size all (unexpand_state (unexpand_byte all tab_size s b))) =
  λs.
    match s {
      MkUnexpandState e h p ↦
        match e {
          MkExpandState c l ↦
            λb.
              λok.
                back_rule
                  all
                  tab_size
                  c
                  l
                  b
                  h
                  p
                  (λsp_input.
                    expand_backspace
                      False
                      tab_size
                      c
                      l
                      b
                      (sp_fact is_backspace b sp_input sp_backspace)
                      (sp_fact (λx. bool_not (is_newline x)) b sp_input sp_not_newline)
                      (sp_fact (λx. bool_not (is_tab x)) b sp_input sp_not_tab))
                  ok
                  (input_sp b)
                  Refl
                  (is_tab b)
                  Refl
                  (bool_or all l)
                  Refl
                  (held_single tab_size c h)
                  Refl
                  (on_stop tab_size (column_after tab_size (MkExpandState c l) b))
                  Refl
        }
    }

theorem keeps_from
      (inv : UnexpandState → Bool)
      (all : Bool)
      (tab_size : Nat)
      (rest : List UInt8)
      (ih : (s : UnexpandState)
        → IsTrue
        (inv s)
        → IsTrue
        (inv (unexpand_state (unexpand_step all tab_size s rest))))
    : (step : UnexpandStep)
      → IsTrue (inv (unexpand_state step))
      → IsTrue (inv (unexpand_state (unexpand_from all tab_size rest step))) =
  λstep.
    match step {
      MkUnexpandStep e1 s1 ↦
        λok.
          J
            (λx _. IsTrue (inv x))
            (ih s1 ok)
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
        → IsTrue
        (inv s)
        → IsTrue
        (inv (unexpand_state (unexpand_byte all tab_size s b))))
      (xs : List UInt8)
    : (s : UnexpandState)
      → IsTrue (inv s)
      → IsTrue (inv (unexpand_state (unexpand_step all tab_size s xs))) =
  match xs {
    Nil ↦ λs. λok. ok;
    Cons b rest ↦
      λs.
        λok.
          keeps_from
            inv
            all
            tab_size
            rest
            (keeps_list inv all tab_size keep rest)
            (unexpand_byte all tab_size s b)
            (keep s b ok)
  }

theorem held_bound
      (inv : UnexpandState → Bool)
      (tab_size : Nat)
      (bounds : (s : UnexpandState)
        → IsTrue
        (inv s)
        → IsTrue
        (leq_nat (state_held s) (effective_spacing tab_size)))
    : (step : UnexpandStep)
      → IsTrue (inv (unexpand_state step))
      → IsTrue (leq_nat (unexpand_held step) (effective_spacing tab_size)) =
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
        → IsTrue
        (inv s)
        → IsTrue
        (inv (unexpand_state (unexpand_byte all tab_size s b))))
      (bounds : (s : UnexpandState)
        → IsTrue
        (inv s)
        → IsTrue
        (leq_nat (state_held s) (effective_spacing tab_size)))
      (start : IsTrue (inv unexpand_start))
      (xs : List UInt8)
    : IsTrue
        (leq_nat
          (unexpand_held (unexpand_step all tab_size unexpand_start xs))
          (effective_spacing tab_size)) =
  held_bound
    inv
    tab_size
    bounds
    (unexpand_step all tab_size unexpand_start xs)
    (keeps_list inv all tab_size keep xs unexpand_start start)

theorem small_bound
      (tab_size : Nat) (s : UnexpandState) (ok : IsTrue (small_ok s))
    : IsTrue (leq_nat (state_held s) (effective_spacing tab_size)) =
  (proof trans for leq_nat)
    (state_held s)
    (Suc Zero)
    (effective_spacing tab_size)
    ok
    (one_le_spacing tab_size)

theorem on_bound
      (tab_size : Nat) (all : Bool)
    : (s : UnexpandState)
      → IsTrue (on_ok tab_size all s)
      → IsTrue (leq_nat (state_held s) (effective_spacing tab_size)) =
  λs.
    match s {
      MkUnexpandState e h p ↦
        λok.
          and_left
            (leq_nat h (effective_spacing tab_size))
            (bool_or (on_fits tab_size (column e) h) (bool_not (bool_or all (leading e))))
            ok
    }

theorem back_bound
      (tab_size : Nat) (all : Bool)
    : (s : UnexpandState)
      → IsTrue (back_ok tab_size all s)
      → IsTrue (leq_nat (state_held s) (effective_spacing tab_size)) =
  λs.
    match s {
      MkUnexpandState e h p ↦
        λok.
          and_left
            (leq_nat h (effective_spacing tab_size))
            (bool_or (back_fits tab_size (column e) h) (bool_not (bool_or all (leading e))))
            ok
    }

theorem bounded_for
      (all : Bool) (tab_size : Nat) (xs : List UInt8) (move : SpMove)
    : IsTrue
        (leq_nat
          (unexpand_held (unexpand_step all tab_size unexpand_start xs))
          (effective_spacing tab_size)) =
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

theorem sp_step
      (f : Classifiers) (tab_size : Nat) (c : Nat) (l : Bool)
    : Equal ExpandStep
        (expand_byte False tab_size (MkExpandState c l) expand_sp)
        (MkExpandStep (Cons UInt8 expand_sp (Nil UInt8)) (MkExpandState (Suc c) l)) =
  trans
    ExpandStep
    (expand_byte False tab_size (MkExpandState c l) expand_sp)
    (MkExpandStep
      (Cons UInt8 expand_sp (Nil UInt8))
      (MkExpandState (Suc c) (bool_and l (is_blank expand_sp))))
    (MkExpandStep (Cons UInt8 expand_sp (Nil UInt8)) (MkExpandState (Suc c) l))
    (expand_other
      False
      tab_size
      c
      l
      expand_sp
      (sp_not_newline_of f)
      (sp_not_backspace_of f)
      (not_and_true (is_tab expand_sp) (sp_not_tab_of f)))
    (cong
      Bool
      ExpandStep
      (bool_and l (is_blank expand_sp))
      l
      (λv. MkExpandStep (Cons UInt8 expand_sp (Nil UInt8)) (MkExpandState (Suc c) v))
      (and_true_right l (is_blank expand_sp) (sp_blank_of f)))

theorem sp_input_step
      (f : Classifiers)
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (b : UInt8)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
    : Equal ExpandStep
        (expand_byte False tab_size (MkExpandState c l) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState (Suc c) l)) =
  first_space_preserves
    tab_size
    c
    l
    b
    sp_input
    (expand_other
      False
      tab_size
      c
      l
      b
      (sp_fact (λx. bool_not (is_newline x)) b sp_input (sp_not_newline_of f))
      (sp_fact (λx. bool_not (is_backspace x)) b sp_input (sp_not_backspace_of f)))
    (sp_not_tab_of f)
    (sp_blank_of f)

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
      (l : Bool)
      (t : UInt8)
      (tab : IsTrue (is_tab t))
      (not_newline : IsTrue (bool_not (is_newline t)))
      (not_backspace : IsTrue (bool_not (is_backspace t)))
    : Equal ExpandStep
        (expand_byte False (Suc m) (MkExpandState c l) t)
        (MkExpandStep
          (held_spaces (stop_distance (Suc m) c))
          (MkExpandState (add c (stop_distance (Suc m) c)) l)) =
  let
    stops = expand_stops False (Suc m) c l t Proved tab Proved not_newline not_backspace;
    step = expand_byte False (Suc m) (MkExpandState c l) t;
    width = length UInt8 (expand_emissions step);
    gap = stop_distance (Suc m) c;
    width_gap = unique_distance m c width stops.2.1 stops.2.2.1 stops.2.2.2.1
  in
    trans
      ExpandStep
      step
      (MkExpandStep (expand_emissions step) (next_expand step))
      (MkExpandStep (held_spaces gap) (MkExpandState (add c gap) l))
      (expand_eta step)
      (expand_parts
        (expand_emissions step)
        (held_spaces gap)
        (next_expand step)
        (MkExpandState (add c gap) l)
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
          (MkExpandState (add c width) l)
          (MkExpandState (add c gap) l)
          stops.2.2.2.2
          (cong Nat ExpandState width gap (λx. MkExpandState (add c x) l) width_gap)))

theorem ht_step
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (t : UInt8)
      (tab : IsTrue (is_tab t))
      (not_newline : IsTrue (bool_not (is_newline t)))
      (not_backspace : IsTrue (bool_not (is_backspace t)))
    : Equal ExpandStep
        (expand_byte False tab_size (MkExpandState c l) t)
        (MkExpandStep
          (held_spaces (stop_distance (effective_spacing tab_size) c))
          (MkExpandState (add c (stop_distance (effective_spacing tab_size) c)) l)) =
  match tab_size {
    Zero ↦ ht_core Zero c l t tab not_newline not_backspace;
    Suc k ↦ ht_core k c l t tab not_newline not_backspace
  }

theorem spaces_run
      (f : Classifiers) (tab_size : Nat) (l : Bool) (k : Nat)
    : (c : Nat)
      → Equal ExpandStep
        (expand_step False tab_size (MkExpandState c l) (held_spaces k))
        (MkExpandStep (held_spaces k) (MkExpandState (add c k) l)) =
  match k {
    Zero ↦ λc. Refl;
    Suc k2 ↦
      λc.
        trans
          ExpandStep
          (expand_from
            tab_size
            (held_spaces k2)
            (expand_byte False tab_size (MkExpandState c l) expand_sp))
          (expand_glue
            (Cons UInt8 expand_sp (Nil UInt8))
            (expand_step False tab_size (MkExpandState (Suc c) l) (held_spaces k2)))
          (MkExpandStep (held_spaces (Suc k2)) (MkExpandState (add c (Suc k2)) l))
          (cong
            ExpandStep
            ExpandStep
            (expand_byte False tab_size (MkExpandState c l) expand_sp)
            (MkExpandStep (Cons UInt8 expand_sp (Nil UInt8)) (MkExpandState (Suc c) l))
            (expand_from tab_size (held_spaces k2))
            (sp_step f tab_size c l))
          (trans
            ExpandStep
            (expand_glue
              (Cons UInt8 expand_sp (Nil UInt8))
              (expand_step False tab_size (MkExpandState (Suc c) l) (held_spaces k2)))
            (MkExpandStep (held_spaces (Suc k2)) (MkExpandState (add (Suc c) k2) l))
            (MkExpandStep (held_spaces (Suc k2)) (MkExpandState (add c (Suc k2)) l))
            (cong
              ExpandStep
              ExpandStep
              (expand_step False tab_size (MkExpandState (Suc c) l) (held_spaces k2))
              (MkExpandStep (held_spaces k2) (MkExpandState (add (Suc c) k2) l))
              (expand_glue (Cons UInt8 expand_sp (Nil UInt8)))
              (spaces_run f tab_size l k2 (Suc c)))
            (cong
              Nat
              ExpandStep
              (add (Suc c) k2)
              (Suc (add c k2))
              (λx. MkExpandStep (held_spaces (Suc k2)) (MkExpandState x l))
              ((proof suc_l for add) c k2)))
  }

theorem spaces_next
      (f : Classifiers) (tab_size : Nat) (c : Nat) (l : Bool) (k : Nat)
    : Equal ExpandState
        (next_expand (expand_step False tab_size (MkExpandState c l) (held_spaces k)))
        (MkExpandState (add c k) l) =
  cong
    ExpandStep
    ExpandState
    (expand_step False tab_size (MkExpandState c l) (held_spaces k))
    (MkExpandStep (held_spaces k) (MkExpandState (add c k) l))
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
        (expand_byte False tab_size (MkExpandState c l) t)
        (MkExpandStep
          (held_spaces (stop_distance (effective_spacing tab_size) c))
          (MkExpandState (add c (stop_distance (effective_spacing tab_size) c)) l)))
      (gap : Equal Nat (stop_distance (effective_spacing tab_size) c) k)
    : Equal ExpandStep
        (expand_step False tab_size (MkExpandState c l) (Cons UInt8 t (Nil UInt8)))
        (expand_step False tab_size (MkExpandState c l) (held_spaces k)) =
  trans
    ExpandStep
    (expand_step False tab_size (MkExpandState c l) (Cons UInt8 t (Nil UInt8)))
    (MkExpandStep
      (held_spaces (stop_distance (effective_spacing tab_size) c))
      (MkExpandState (add c (stop_distance (effective_spacing tab_size) c)) l))
    (expand_step False tab_size (MkExpandState c l) (held_spaces k))
    (single_byte
      tab_size
      (MkExpandState c l)
      t
      (held_spaces (stop_distance (effective_spacing tab_size) c))
      (MkExpandState (add c (stop_distance (effective_spacing tab_size) c)) l)
      step)
    (J
      (λx _.
        Equal
          ExpandStep
          (MkExpandStep
            (held_spaces (stop_distance (effective_spacing tab_size) c))
            (MkExpandState (add c (stop_distance (effective_spacing tab_size) c)) l))
          (expand_step False tab_size (MkExpandState c l) (held_spaces x)))
      (sym
        ExpandStep
        (expand_step
          False
          tab_size
          (MkExpandState c l)
          (held_spaces (stop_distance (effective_spacing tab_size) c)))
        (MkExpandStep
          (held_spaces (stop_distance (effective_spacing tab_size) c))
          (MkExpandState (add c (stop_distance (effective_spacing tab_size) c)) l))
        (spaces_run f tab_size l (stop_distance (effective_spacing tab_size) c) c))
      gap)

theorem ht_as_spaces
      (f : Classifiers)
      (tab_size : Nat)
      (c : Nat)
      (l : Bool)
      (k : Nat)
      (gap : Equal Nat (stop_distance (effective_spacing tab_size) c) k)
    : Equal ExpandStep
        (expand_step False tab_size (MkExpandState c l) (Cons UInt8 unexpand_ht (Nil UInt8)))
        (expand_step False tab_size (MkExpandState c l) (held_spaces k)) =
  tab_as_spaces
    f
    tab_size
    c
    l
    unexpand_ht
    k
    (ht_step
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
      (gap : Equal Nat (stop_distance (effective_spacing tab_size) c) k)
    : Equal ExpandStep
        (expand_step False tab_size (MkExpandState c l) (Cons UInt8 b (Nil UInt8)))
        (expand_step False tab_size (MkExpandState c l) (held_spaces k)) =
  tab_as_spaces
    f
    tab_size
    c
    l
    b
    k
    (ht_step tab_size c l b tab (tab_not_newline b tab) (tab_not_backspace b tab))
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
    : IsTrue (lt_nat Zero (stop_distance (effective_spacing tab_size) c)) =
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

**Counting stops.** `stop_distance` counts down with the column instead of
computing a remainder, so its facts follow by induction on the column.
`unique_distance` is the one bridge to the divisibility form of
`expand_stops`.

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
   `ExpandState`, `MkExpandState`, `ExpandStep`, `MkExpandStep`,
   `expand_start`, `expand_sp`, `is_tab`, `is_backspace`, `expand_byte`,
   `expand_step`, `expand_list` and the theorems `expand_newline`,
   `expand_backspace`, `expand_other`, `expand_stops` and `expand_chunked`
   from `Data.Text.Expand`; `is_newline` from `Data.Text.Lines`; `is_blank`
   from `Data.Text.Fold`; `Divides` and `MkDivides` from
   `Algorithm.Numeric.Gcd`; `list_append`, its `assoc` and `right_unit`
   proofs, and `list_all` from `Data.Collections.Derived`; `length` from
   `Data.Collections.List`; `add`, `add_cancel_r`, `mul` and the `zero_l`,
   `suc_l` and `comm` proofs for `add` from `Data.Numeric.Nat.Arithmetic`;
   `sub`, `lt_nat`, its order proofs, and `leq_nat_add_left_bound` from
   `Data.Numeric.Nat.Order`; `IsTrue`, `leq_nat` and its `refl`, `trans` and
   `antisym` proofs, `bool_and`, `bool_not`, `bool_or`, `uint8_deceq_eq` and
   `uint8_deceq_sound` from `Core.Classes.LawfulClasses`; `Both` from
   `Core.Logic.And`; `And` from `Core.Logic.Conjunction`; and `cong`, `sym`
   and `trans` from `Core.Logic.Transport`. Nothing in `Data.Text.Expand`
   changes.
5. **`trusted_base()` delta.** **Zero.** The entry declares no postulate,
   `Axiom`, foreign declaration or primitive, and loading it leaves the
   `trusted_base()` identity set unchanged. The byte-disjointness lemmas use
   the prelude's `int_eq_sound`, which is already in the identity set. No law
   needs kernel conversion of `bytes_to_list` or `uint8_to_int`.
6. **Proof families.** `unexpand_round_trip` rests on `round_list`,
   `byte_round`, `reached_state`, `ht_as_spaces` and `unique_distance`.
   `unexpand_column_agreement` rests on `column_agree` and `byte_column`.
   `unexpand_chunked` rests on `ustep_parts`, `uchunk_emissions` and
   `uchunk_state`. `unexpand_bounded` rests on `classify_move`, `bounded_by`
   and the rule lemmas `small_rule`, `on_rule` and `back_rule`.
   `unexpand_single_blank` rests on `first_space_preserves` and `l5_first`;
   `unexpand_converts`, `unexpand_tab_absorbs` and `unexpand_leading_scope`
   rest on `rule_converts`, `rule_absorbs` and `rule_copies`.
7. **Consumers.** The coreutils `unexpand` client.
8. **Validation.** A targeted elaborator test checks the trust identity set
   and the eight laws at their stated types, evaluates the spec's worked rows
   whole and split inside a held run, and runs mutation controls for the held
   count at a chunk split, a held single before a nonblank, and the HT for a
   held single.
