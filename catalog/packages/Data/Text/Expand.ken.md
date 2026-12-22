# Expanding tabs to fixed stops

`Data.Text.Expand` replaces HT bytes with SP bytes up to the next tab stop,
where stops lie every `tab_size` columns. With `initial` set it expands only
the tabs at the start of a line, as `expand -i` does. The step function works
on chunks and carries the column between them, and its laws prove that any
chunking gives the result of the whole input.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The coreutils `expand` tool in the C locale (`LC_ALL=C expand [-i] [-t N]`)
counts one column per byte. An HT moves to the next multiple of `N`, BS moves
back one column, LF starts a new line at column zero, and every other byte,
CR included, moves forward one. This package is the pure byte operation; the
client parses options, reads chunks and writes the result.

A tool reads a large file in bounded chunks, and a line may cross a chunk
boundary. `expand_step` holds no bytes back: it carries only the column, the
distance to the next stop, and whether the line is still blank so far.
`expand_chunked` proves that two steps give the emissions and the final state
of one step over the concatenation.

The byte laws `expand_newline`, `expand_backspace` and `expand_other` give the
result of each kind of byte. `expand_stops` gives the spaces for a converted
tab: at least one and at most `tab_size` of them, ending on a stop.
`expand_no_tab` says that without `-i` every emitted byte is `expand_sp` or a
byte that is not HT. The coherence laws say that the carried distance always
agrees with the column, and connect the stop test to divisibility of the
column.

The contract is spec §80,
[Expanding tabs to fixed stops](../../../../spec/50-stdlib/80-tab-expansion.md).

## Definition

### State and steps

`MkExpandState column to_stop leading` holds the column of the next byte, the
number of columns from it to the next stop (zero on a stop), and whether every
byte since the last LF has been a blank. It holds no input or output bytes.
`expand_column` and `expand_leading` read the first and last fields, and
`expand_on_stop` is true exactly when the distance is zero. `MkExpandStep
emitted next` holds one call's emissions in order and the state to carry into
the next call. `expand_start` is column zero at the start of a line.

`expand_sp` is ASCII SP, `0x20`, and every space that a converted tab emits is
`expand_sp`. `is_tab` tests for HT (`09`) and `is_backspace` for BS (`08`).
LF is `is_newline` from `Data.Text.Lines`, and the blank test for the leading
flag is `is_blank` from `Data.Text.Fold`, true for SP and HT.

```ken
import Algorithm.Numeric.Gcd (Divides, MkDivides)

import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_not, bool_or, leq_nat)

import Core.Logic.And (Both)

import Core.Logic.Or (Or, Inl, Inr)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_all, list_append)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add, add_cancel_r, mul)

import Data.Numeric.Nat.Order (leq_nat_weaken_right, lt_nat, sub)

import Data.Text.Fold (is_blank)

import Data.Text.Lines (is_newline)

pub data ExpandState = MkExpandState Nat Nat Bool

export MkExpandState

pub const expand_start : ExpandState = MkExpandState Zero Zero True

pub fn expand_column (s : ExpandState) : Nat =
  match s {
    MkExpandState c t l ↦ c
  }

pub fn expand_leading (s : ExpandState) : Bool =
  match s {
    MkExpandState c t l ↦ l
  }

pub fn expand_on_stop (s : ExpandState) : Bool =
  match s {
    MkExpandState c t l ↦
      match t {
        Zero ↦ True;
        Suc u ↦ False
      }
  }

pub data ExpandStep = MkExpandStep (List UInt8) ExpandState

export MkExpandStep

pub const expand_sp : UInt8 = (32 : UInt8)

pub fn is_tab (b : UInt8) : Bool = eq_int (uint8_to_int b) (9 : Int)

pub fn is_backspace (b : UInt8) : Bool = eq_int (uint8_to_int b) (8 : Int)
```

`expand_byte` reads one byte from a state. `expand_step` walks a chunk: each
byte's emissions come before the emissions of the rest of the chunk, and the
state each byte returns is the state the next byte reads. An empty chunk
emits nothing and returns its starting state.

`expand_list` expands a whole input from `expand_start`, and `expand_bytes`
is `expand_list` through the byte views. There is nothing to flush at the
end of input, so an unterminated last line needs no final call.

```ken
pub fn expand_byte
      (initial : Bool) (tab_size : Nat) (s : ExpandState) (b : UInt8)
    : ExpandStep =
  match s {
    MkExpandState c t l ↦
      byte_rule
        (last_offset tab_size)
        c
        t
        l
        b
        (is_newline b)
        (bool_and (is_tab b) (converts initial l))
        (is_backspace b)
  }

pub fn expand_step
      (initial : Bool) (tab_size : Nat) (s : ExpandState) (xs : List UInt8)
    : ExpandStep =
  match xs {
    Nil ↦ MkExpandStep (Nil UInt8) s;
    Cons b rest ↦
      match expand_byte initial tab_size s b {
        MkExpandStep e1 s1 ↦
          match expand_step initial tab_size s1 rest {
            MkExpandStep e2 s2 ↦ MkExpandStep (list_append UInt8 e1 e2) s2
          }
      }
  }

pub fn expand_list (initial : Bool) (tab_size : Nat) (xs : List UInt8) : List UInt8 =
  emissions (expand_step initial tab_size expand_start xs)

pub fn expand_bytes (initial : Bool) (tab_size : Nat) (b : Bytes) : Bytes =
  list_to_bytes (expand_list initial tab_size (bytes_to_list b))
```

### The stop distance

`expand_width` is the spacing between stops: `tab_size`, or one when
`tab_size` is zero, so zero spacing behaves as spacing one. It is the
successor of `last_offset tab_size`, and `m` below names that offset.

The distance field is a countdown. `forward_one m t` is the distance after
one column forward: one less, or `m` after a stop. `back_one m t` is the
distance after one column back: one more, or zero when it was already `m`.
`back_stop` applies it only from a positive column, since BS stays put at
column zero. `tab_gap m t` is the number of SPs an HT emits: `t` short of a
stop, and a whole width `m + 1` on a stop. None of these looks at the column.

`countdown m c` is the distance the column `c` should carry: zero at column
zero, then `forward_one` once per column. A state is `coherent` for
`tab_size` when its distance is `countdown` of its column. The flag is not
constrained. `countdown` and `coherent` are for proofs; no byte transition
calls either of them.

```ken
fn last_offset (tab_size : Nat) : Nat =
  match tab_size {
    Zero ↦ Zero;
    Suc m ↦ m
  }

pub fn expand_width (tab_size : Nat) : Nat = Suc (last_offset tab_size)

fn forward_one (m : Nat) (t : Nat) : Nat =
  match t {
    Zero ↦ m;
    Suc u ↦ u
  }

fn back_one (m : Nat) (t : Nat) : Nat = back_pick t (leq_nat m t)

fn back_pick (t : Nat) (at_last : Bool) : Nat =
  match at_last {
    True ↦ Zero;
    False ↦ Suc t
  }

fn back_stop (m : Nat) (c : Nat) (t : Nat) : Nat =
  match c {
    Zero ↦ t;
    Suc c2 ↦ back_one m t
  }

fn tab_gap (m : Nat) (t : Nat) : Nat =
  match t {
    Zero ↦ Suc m;
    Suc u ↦ t
  }

fn countdown (m : Nat) (c : Nat) : Nat =
  match c {
    Zero ↦ Zero;
    Suc c2 ↦ forward_one m (countdown m c2)
  }

pub fn coherent (tab_size : Nat) (s : ExpandState) : Omega =
  match s {
    MkExpandState c t l ↦ Equal Nat t (countdown (last_offset tab_size) c)
  }
```

### The byte rules

On each byte `b` from column `c` with distance `t` the step applies the first
rule that fits:

1. If `b` is LF, emit it and return `expand_start`.
2. If `b` is HT and converts, emit `tab_gap m t` SPs, move the column that
   far, and set the distance to zero. The leading flag is unchanged.
3. If `b` is BS, emit it, move the column back one, stopping at zero, set the
   distance by `back_stop`, and clear the leading flag.
4. Otherwise emit `b`, move the column forward one, set the distance by
   `forward_one`, and keep the leading flag only if `b` is a blank.

An HT converts when `initial` is false, or when it is still in the leading
blanks of its line. Under `-i` a later HT falls to rule 4: it is copied and
counts as one column.

On a coherent state the gap is the number of SPs to the next multiple of the
width: between one and the width, and a whole width on a stop, never zero.
Every rule keeps the state coherent. Rule 2 does work proportional to the
gap, and BS from a positive column compares `m` with `t`; no rule walks the
column.

`byte_rule` takes the three byte tests as arguments rather than computing
them, and `expand_byte` passes in `is_newline b`, the HT test combined with
`converts`, and `is_backspace b`. It reads the spacing only through `m`.

```ken
fn converts (initial : Bool) (leading : Bool) : Bool = bool_or (bool_not initial) leading

fn expand_spaces (k : Nat) : List UInt8 =
  match k {
    Zero ↦ Nil UInt8;
    Suc k2 ↦ Cons UInt8 expand_sp (expand_spaces k2)
  }

fn tab_step (m : Nat) (c : Nat) (t : Nat) (l : Bool) : ExpandStep =
  MkExpandStep (expand_spaces (tab_gap m t)) (MkExpandState (add c (tab_gap m t)) Zero l)

fn byte_rule
      (m : Nat)
      (c : Nat)
      (t : Nat)
      (l : Bool)
      (b : UInt8)
      (newline : Bool)
      (converted_tab : Bool)
      (backspace : Bool)
    : ExpandStep =
  match newline {
    True ↦ MkExpandStep (Cons UInt8 b (Nil UInt8)) expand_start;
    False ↦
      match converted_tab {
        True ↦ tab_step m c t l;
        False ↦
          match backspace {
            True ↦
              MkExpandStep
                (Cons UInt8 b (Nil UInt8))
                (MkExpandState (sub c (Suc Zero)) (back_stop m c t) False);
            False ↦
              MkExpandStep
                (Cons UInt8 b (Nil UInt8))
                (MkExpandState (Suc c) (forward_one m t) (bool_and l (is_blank b)))
          }
      }
  }
```

## Using it

A client keeps `initial` and `tab_size` fixed, writes each step's emissions,
and passes the returned state unchanged to the next chunk. At an LF the state
returns to `expand_start` whatever came before, so each line is expanded from
the same state. The example reads that from `expand_newline`.

```ken example
fn expand_example_state (step : ExpandStep) : ExpandState =
  match step {
    MkExpandStep emitted after ↦ after
  }

theorem expand_example_line_restart
      (initial : Bool)
      (tab_size : Nat)
      (s : ExpandState)
      (b : UInt8)
      (newline : IsTrue (is_newline b))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
      (not_tab : IsTrue (bool_not (is_tab b)))
    : Equal ExpandState (expand_example_state (expand_byte initial tab_size s b)) expand_start =
  cong
    ExpandStep
    ExpandState
    (expand_byte initial tab_size s b)
    (MkExpandStep (Cons UInt8 b (Nil UInt8)) expand_start)
    expand_example_state
    (expand_newline initial tab_size s b newline not_backspace not_tab)
```

## Laws & proofs

### Helpers in the law statements

`is_expand_sp` asks for a byte equal to `expand_sp`. `sp_or_not_tab` asks for
a byte equal to `expand_sp` or not HT. `emissions` and `next` are the two
fields of a step. `expand_join_steps` feeds two chunks in order, carrying the
first returned state into the second call, and joins their emissions.

```ken
fn is_expand_sp (b : UInt8) : Omega = Equal UInt8 b expand_sp

fn sp_or_not_tab (b : UInt8) : Omega =
  ‖ Or (Equal UInt8 b expand_sp) (IsTrue (bool_not (is_tab b))) ‖

fn emissions (step : ExpandStep) : List UInt8 =
  match step {
    MkExpandStep emitted s ↦ emitted
  }

fn next (step : ExpandStep) : ExpandState =
  match step {
    MkExpandStep emitted s ↦ s
  }

fn expand_join_steps
      (initial : Bool) (tab_size : Nat) (s : ExpandState) (a : List UInt8) (b : List UInt8)
    : ExpandStep =
  match expand_step initial tab_size s a {
    MkExpandStep e1 s1 ↦
      match expand_step initial tab_size s1 b {
        MkExpandStep e2 s2 ↦ MkExpandStep (list_append UInt8 e1 e2) s2
      }
  }
```

### The ten laws

The three byte laws take the tests that select their rule as premises,
including the two that say the byte is not one of the other special bytes;
LF, BS and HT are distinct bytes, so the premises exclude no input. Each is
`rule_at`, which rewrites the three tests of `byte_rule` to their values.
`expand_stops` takes a coherent state, rewrites the byte to `tab_step`, and
reads the five parts from the stop facts. `expand_no_tab` walks the chunk
with `byte_no_tab`, and `expand_chunked` compares the emissions and the state
separately. The four coherence laws rest on the countdown facts in
[Coherence](#coherence).

`expand_no_tab` is weaker than the absence of HT in the output. To conclude
that no emitted byte is HT a client also needs `is_tab expand_sp = False`,
which the kernel cannot compute because it does not reduce `uint8_to_int` of
a literal.

```ken
pub theorem expand_newline
      (initial : Bool)
      (tab_size : Nat)
      (s : ExpandState)
      (b : UInt8)
      (newline : IsTrue (is_newline b))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
      (not_tab : IsTrue (bool_not (is_tab b)))
    : Equal ExpandStep
        (expand_byte initial tab_size s b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) expand_start) =
  match s {
    MkExpandState c t l ↦
      rule_at
        (last_offset tab_size)
        c
        t
        l
        b
        (is_newline b)
        (bool_and (is_tab b) (converts initial l))
        (is_backspace b)
        True
        (bool_and (is_tab b) (converts initial l))
        (is_backspace b)
        newline
        Refl
        Refl
  }

pub theorem expand_backspace
      (initial : Bool)
      (tab_size : Nat)
      (c : Nat)
      (t : Nat)
      (l : Bool)
      (b : UInt8)
      (backspace : IsTrue (is_backspace b))
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_tab : IsTrue (bool_not (is_tab b)))
    : Equal ExpandStep
        (expand_byte initial tab_size (MkExpandState c t l) b)
        (MkExpandStep
          (Cons UInt8 b (Nil UInt8))
          (MkExpandState (sub c (Suc Zero)) (back_stop (last_offset tab_size) c t) False)) =
  rule_at
    (last_offset tab_size)
    c
    t
    l
    b
    (is_newline b)
    (bool_and (is_tab b) (converts initial l))
    (is_backspace b)
    False
    False
    True
    (false_of_not (is_newline b) not_newline)
    (and_left_false (is_tab b) (converts initial l) (false_of_not (is_tab b) not_tab))
    backspace

pub theorem expand_other
      (initial : Bool)
      (tab_size : Nat)
      (c : Nat)
      (t : Nat)
      (l : Bool)
      (b : UInt8)
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
      (not_converted : IsTrue (bool_not (bool_and (is_tab b) (converts initial l))))
    : Equal ExpandStep
        (expand_byte initial tab_size (MkExpandState c t l) b)
        (MkExpandStep
          (Cons UInt8 b (Nil UInt8))
          (MkExpandState
            (Suc c)
            (forward_one (last_offset tab_size) t)
            (bool_and l (is_blank b)))) =
  rule_at
    (last_offset tab_size)
    c
    t
    l
    b
    (is_newline b)
    (bool_and (is_tab b) (converts initial l))
    (is_backspace b)
    False
    False
    False
    (false_of_not (is_newline b) not_newline)
    (false_of_not (bool_and (is_tab b) (converts initial l)) not_converted)
    (false_of_not (is_backspace b) not_backspace)

pub fn expand_stops
      (initial : Bool)
      (tab_size : Nat)
      (c : Nat)
      (t : Nat)
      (l : Bool)
      (b : UInt8)
      (valid : coherent tab_size (MkExpandState c t l))
      (positive : IsTrue (lt_nat Zero tab_size))
      (tab : IsTrue (is_tab b))
      (converted : IsTrue (converts initial l))
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
    : (spaces : list_all
        UInt8
        is_expand_sp
        (emissions (expand_byte initial tab_size (MkExpandState c t l) b)))
      × (at_least_one : IsTrue
          (lt_nat
            Zero
            (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c t l) b)))))
      × (at_most_n : IsTrue
          (leq_nat
            (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c t l) b)))
            tab_size))
      × (on_stop : Divides
          tab_size
          (add
            c
            (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c t l) b)))))
      × Equal ExpandState
        (next (expand_byte initial tab_size (MkExpandState c t l) b))
        (MkExpandState
          (add
            c
            (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c t l) b))))
          Zero
          l) =
  J
    (λst _. stops_type tab_size c l st)
    (stops_tab tab_size c t l positive valid)
    (sym
      ExpandStep
      (expand_byte initial tab_size (MkExpandState c t l) b)
      (tab_step (last_offset tab_size) c t l)
      (rule_at
        (last_offset tab_size)
        c
        t
        l
        b
        (is_newline b)
        (bool_and (is_tab b) (converts initial l))
        (is_backspace b)
        False
        True
        (is_backspace b)
        (false_of_not (is_newline b) not_newline)
        (and_both (is_tab b) (converts initial l) tab converted)
        Refl))

pub theorem expand_no_tab
      (tab_size : Nat) (s : ExpandState) (xs : List UInt8)
    : list_all UInt8 sp_or_not_tab (emissions (expand_step False tab_size s xs)) =
  match xs {
    Nil ↦ Proved;
    Cons b rest ↦
      J
        (λys _. list_all UInt8 sp_or_not_tab ys)
        (all_append
          sp_or_not_tab
          (emissions (expand_byte False tab_size s b))
          (emissions (expand_step False tab_size (next (expand_byte False tab_size s b)) rest))
          (byte_no_tab tab_size s b)
          (expand_no_tab tab_size (next (expand_byte False tab_size s b)) rest))
        (sym
          (List UInt8)
          (emissions (expand_step False tab_size s (Cons UInt8 b rest)))
          (list_append
            UInt8
            (emissions (expand_byte False tab_size s b))
            (emissions
              (expand_step False tab_size (next (expand_byte False tab_size s b)) rest)))
          (join_emissions False tab_size rest (expand_byte False tab_size s b)))
  }

pub theorem expand_chunked
      (initial : Bool) (tab_size : Nat) (s : ExpandState) (a : List UInt8) (b : List UInt8)
    : Equal ExpandStep
        (expand_step initial tab_size s (list_append UInt8 a b))
        (expand_join_steps initial tab_size s a b) =
  let
    whole = expand_step initial tab_size s (list_append UInt8 a b);
    first = expand_step initial tab_size s a;
    joined = join_from initial tab_size b first;
    second = expand_step initial tab_size (next first) b
  in
    trans
      ExpandStep
      whole
      (MkExpandStep (list_append UInt8 (emissions first) (emissions second)) (next second))
      joined
      (trans
        ExpandStep
        whole
        (MkExpandStep (emissions whole) (next whole))
        (MkExpandStep (list_append UInt8 (emissions first) (emissions second)) (next second))
        (step_parts whole)
        (step_from_parts
          (emissions whole)
          (list_append UInt8 (emissions first) (emissions second))
          (next whole)
          (next second)
          (chunk_emissions initial tab_size b a s)
          (chunk_next initial tab_size b a s)))
      (sym
        ExpandStep
        joined
        (MkExpandStep (list_append UInt8 (emissions first) (emissions second)) (next second))
        (trans
          ExpandStep
          joined
          (MkExpandStep (emissions joined) (next joined))
          (MkExpandStep (list_append UInt8 (emissions first) (emissions second)) (next second))
          (step_parts joined)
          (step_from_parts
            (emissions joined)
            (list_append UInt8 (emissions first) (emissions second))
            (next joined)
            (next second)
            (join_emissions initial tab_size b first)
            (join_next initial tab_size b first))))

pub theorem expand_start_coherent (tab_size : Nat) : coherent tab_size expand_start = Proved

pub theorem expand_preserves_coherence
      (initial : Bool)
      (tab_size : Nat)
      (s : ExpandState)
      (b : UInt8)
      (valid : coherent tab_size s)
    : coherent tab_size (next (expand_byte initial tab_size s b)) =
  preserves_at initial tab_size b s valid

pub fn expand_on_stop_divides
      (tab_size : Nat)
      (s : ExpandState)
      (valid : coherent tab_size s)
      (stop : IsTrue (expand_on_stop s))
    : Divides (expand_width tab_size) (expand_column s) =
  stop_divides_at tab_size s valid stop

pub theorem expand_divides_on_stop
      (tab_size : Nat)
      (s : ExpandState)
      (valid : coherent tab_size s)
      (divides : Divides (expand_width tab_size) (expand_column s))
    : IsTrue (expand_on_stop s) =
  divides_stop_at tab_size s valid divides
```

### Bool and byte facts

`false_of_not`, `and_both`, `and_left_false` and `not_of_and_true` move
between a Boolean test and its value. `codes_apart` turns a false integer
comparison into a proof, and `newline_not_tab` uses it to show that LF is not
HT. `rule_at` rewrites the three tests that `byte_rule` reads.

```ken
theorem false_of_not (x : Bool) : IsTrue (bool_not x) → Equal Bool x False =
  match x {
    True ↦ λh. absurd h;
    False ↦ λh. Proved
  }

theorem and_both (x : Bool) (y : Bool) : IsTrue x → IsTrue y → IsTrue (bool_and x y) =
  match x {
    True ↦ λhx. λhy. hy;
    False ↦ λhx. absurd hx
  }

theorem and_left_false
      (x : Bool) (y : Bool) (h : Equal Bool x False)
    : Equal Bool (bool_and x y) False =
  J (λv _. Equal Bool (bool_and v y) False) Proved (sym Bool x False h)

theorem not_of_and_true (x : Bool) : Equal Bool (bool_and x True) False → IsTrue (bool_not x) =
  match x {
    True ↦ λh. absurd h;
    False ↦ λh. Proved
  }

theorem codes_apart
      (a : Int) (b : Int) (apart : Equal Int a b → Equal Bool True False)
    : (v : Bool) → Equal Bool (eq_int a b) v → IsTrue (bool_not (eq_int a b)) =
  λv.
    match v {
      True ↦ λe. absurd (apart (int_eq_sound a b e));
      False ↦ λe. J (λw _. IsTrue (bool_not w)) Proved (sym Bool (eq_int a b) False e)
    }

theorem newline_not_tab
      (b : UInt8) (newline : IsTrue (is_newline b))
    : IsTrue (bool_not (is_tab b)) =
  J
    (λx _. IsTrue (bool_not (eq_int x (9 : Int))))
    (codes_apart (10 : Int) (9 : Int) (λe. absurd e) (eq_int (10 : Int) (9 : Int)) Proved)
    (sym Int (uint8_to_int b) (10 : Int) (int_eq_sound (uint8_to_int b) (10 : Int) newline))

theorem rule_at
      (m : Nat)
      (c : Nat)
      (t : Nat)
      (l : Bool)
      (b : UInt8)
      (n1 : Bool)
      (t1 : Bool)
      (k1 : Bool)
      (n2 : Bool)
      (t2 : Bool)
      (k2 : Bool)
      (en : Equal Bool n1 n2)
      (et : Equal Bool t1 t2)
      (ek : Equal Bool k1 k2)
    : Equal ExpandStep (byte_rule m c t l b n1 t1 k1) (byte_rule m c t l b n2 t2 k2) =
  J
    (λn _. Equal ExpandStep (byte_rule m c t l b n1 t1 k1) (byte_rule m c t l b n t2 k2))
    (J
      (λv _. Equal ExpandStep (byte_rule m c t l b n1 t1 k1) (byte_rule m c t l b n1 v k2))
      (J
        (λk _. Equal ExpandStep (byte_rule m c t l b n1 t1 k1) (byte_rule m c t l b n1 t1 k))
        Refl
        ek)
      et)
    en
```

### Stops

`GapSpec n c k` holds the three facts about a gap `k` from column `c`: it is
positive, at most `n`, and `c + k` is a multiple of `n`. `stop_gap n c` is the
gap that the column alone determines: `n` at column zero, then one less per
column, and back to `n` after it reaches one. `gap_spec` proves the three
facts for `stop_gap` by induction on the column, and `gap_next` is its step:
a gap of one becomes `n` and the quotient grows by one, and a larger gap
shrinks by one over the same multiple. `stop_gap` is proof-side: `gap_eq` in
[Coherence](#coherence) shows that on a coherent state `tab_gap` equals it.

`expand_spaces k` has length `k` and holds only `expand_sp`. `stops_type` is
the result type of `expand_stops` for any step, `stops_of_gap` builds it for a
run of `k` SPs, and `stops_tab` refuses zero spacing by the `positive` premise
and rewrites the coherent gap to `stop_gap`.

```ken
fn gap_after (n : Nat) (gap : Nat) : Nat =
  match gap {
    Zero ↦ n;
    Suc g ↦
      match g {
        Zero ↦ n;
        Suc h ↦ g
      }
  }

fn stop_gap (n : Nat) (c : Nat) : Nat =
  match c {
    Zero ↦ n;
    Suc c2 ↦ gap_after n (stop_gap n c2)
  }

data GapSpec (n : Nat) (c : Nat) (k : Nat) : Type where {
  MkGapSpec :
    IsTrue (lt_nat Zero k) → IsTrue (leq_nat k n) → Divides n (add c k) → GapSpec n c k
}

fn gap_next
      (m : Nat) (c : Nat) (g : Nat)
    : GapSpec (Suc m) c g → GapSpec (Suc m) (Suc c) (gap_after (Suc m) g) =
  match g {
    Zero ↦
      λspec.
        match spec {
          MkGapSpec pos bound div ↦ absurd pos
        };
    Suc g1 ↦
      match g1 {
        Zero ↦
          λspec.
            match spec {
              MkGapSpec pos bound div ↦
                match div {
                  MkDivides q eq ↦
                    MkGapSpec
                      (Suc m)
                      (Suc c)
                      (Suc m)
                      Proved
                      ((proof refl for leq_nat) (Suc m))
                      (MkDivides
                        (Suc m)
                        (add (Suc c) (Suc m))
                        (Suc q)
                        (cong Nat Nat (Suc c) (mul (Suc m) q) (λx. add x (Suc m)) eq))
                }
            };
        Suc h ↦
          λspec.
            match spec {
              MkGapSpec pos bound div ↦
                match div {
                  MkDivides q eq ↦
                    MkGapSpec
                      (Suc m)
                      (Suc c)
                      (Suc h)
                      Proved
                      (leq_nat_weaken_right (Suc h) m bound)
                      (MkDivides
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
                          eq))
                }
            }
      }
  }

fn gap_spec (m : Nat) (c : Nat) : GapSpec (Suc m) c (stop_gap (Suc m) c) =
  match c {
    Zero ↦
      MkGapSpec
        (Suc m)
        Zero
        (Suc m)
        Proved
        ((proof refl for leq_nat) (Suc m))
        (MkDivides (Suc m) (add Zero (Suc m)) (Suc Zero) Refl);
    Suc c2 ↦ gap_next m c2 (stop_gap (Suc m) c2) (gap_spec m c2)
  }

theorem spaces_length (k : Nat) : Equal Nat (length UInt8 (expand_spaces k)) k =
  match k {
    Zero ↦ Proved;
    Suc k2 ↦ cong Nat Nat (length UInt8 (expand_spaces k2)) k2 Suc (spaces_length k2)
  }

theorem spaces_all (k : Nat) : list_all UInt8 is_expand_sp (expand_spaces k) =
  match k {
    Zero ↦ Proved;
    Suc k2 ↦
      trunc_intro
        (Both
          (is_expand_sp expand_sp)
          (list_all UInt8 is_expand_sp (expand_spaces k2))
          Proved
          (spaces_all k2))
  }

fn stops_type (tab_size : Nat) (c : Nat) (l : Bool) (st : ExpandStep) : Type =
  (spaces : list_all UInt8 is_expand_sp (emissions st))
    × (at_least_one : IsTrue (lt_nat Zero (length UInt8 (emissions st))))
    × (at_most_n : IsTrue (leq_nat (length UInt8 (emissions st)) tab_size))
    × (on_stop : Divides tab_size (add c (length UInt8 (emissions st))))
    × Equal ExpandState (next st) (MkExpandState (add c (length UInt8 (emissions st))) Zero l)

fn stops_of_gap
      (m : Nat) (c : Nat) (l : Bool) (k : Nat) (spec : GapSpec (Suc m) c k)
    : stops_type (Suc m) c l (MkExpandStep (expand_spaces k) (MkExpandState (add c k) Zero l)) =
  match spec {
    MkGapSpec pos bound div ↦
      (spaces_all k,
        J
          (λj _.IsTrue (lt_nat Zero j))
          pos
          (sym Nat (length UInt8 (expand_spaces k)) k (spaces_length k)),
        J
          (λj _.IsTrue (leq_nat j (Suc m)))
          bound
          (sym Nat (length UInt8 (expand_spaces k)) k (spaces_length k)),
        J
          (λj _.Divides (Suc m) (add c j))
          div
          (sym Nat (length UInt8 (expand_spaces k)) k (spaces_length k)),
        cong
          Nat
          ExpandState
          k
          (length UInt8 (expand_spaces k))
          (λj.MkExpandState (add c j) Zero l)
          (sym Nat (length UInt8 (expand_spaces k)) k (spaces_length k)))
  }

fn stops_coherent
      (m : Nat) (c : Nat) (l : Bool)
    : stops_type (Suc m) c l (tab_step m c (countdown m c) l) =
  J
    (λk _.
      stops_type (Suc m) c l (MkExpandStep (expand_spaces k) (MkExpandState (add c k) Zero l)))
    (stops_of_gap m c l (stop_gap (Suc m) c) (gap_spec m c))
    (sym Nat (tab_gap m (countdown m c)) (stop_gap (Suc m) c) (gap_eq m c))

fn stops_tab
      (tab_size : Nat) (c : Nat) (t : Nat) (l : Bool)
    : IsTrue (lt_nat Zero tab_size)
      → coherent tab_size (MkExpandState c t l)
      → stops_type tab_size c l (tab_step (last_offset tab_size) c t l) =
  match tab_size {
    Zero ↦ λpositive. λvalid. absurd positive;
    Suc m ↦
      λpositive.
        λvalid.
          J
            (λx _. stops_type (Suc m) c l (tab_step m c x l))
            (stops_coherent m c l)
            (sym Nat t (countdown m c) valid)
  }
```

### Emitted bytes without `-i`

`all_append` joins two `list_all` proofs over a concatenation. `rule_no_tab`
handles one byte: an LF is not HT, a converted tab emits only `expand_sp`,
and any other byte that reaches rule 3 or 4 is not HT, because without `-i`
every HT converts.

```ken
theorem all_append
      (p : UInt8 → Omega) (xs : List UInt8) (ys : List UInt8)
    : list_all UInt8 p xs → list_all UInt8 p ys → list_all UInt8 p (list_append UInt8 xs ys) =
  match xs {
    Nil ↦ λhx. λhy. hy;
    Cons x rest ↦
      λhx.
        λhy.
          elim_trunc
            (list_all UInt8 p (list_append UInt8 (Cons UInt8 x rest) ys))
            (λpair.
              match pair {
                Both first others ↦
                  trunc_intro
                    (Both
                      (p x)
                      (list_all UInt8 p (list_append UInt8 rest ys))
                      first
                      (all_append p rest ys others hy))
              })
            hx
  }

theorem kept_byte
      (b : UInt8) (kept : sp_or_not_tab b)
    : list_all UInt8 sp_or_not_tab (Cons UInt8 b (Nil UInt8)) =
  trunc_intro (Both (sp_or_not_tab b) (Equal Bool True True) kept Proved)

theorem not_tab_kept (b : UInt8) (not_tab : IsTrue (bool_not (is_tab b))) : sp_or_not_tab b =
  trunc_intro (Inr (Equal UInt8 b expand_sp) (IsTrue (bool_not (is_tab b))) not_tab)

theorem spaces_kept (k : Nat) : list_all UInt8 sp_or_not_tab (expand_spaces k) =
  match k {
    Zero ↦ Proved;
    Suc k2 ↦
      trunc_intro
        (Both
          (sp_or_not_tab expand_sp)
          (list_all UInt8 sp_or_not_tab (expand_spaces k2))
          (trunc_intro
            (Inl
              (Equal UInt8 expand_sp expand_sp)
              (IsTrue (bool_not (is_tab expand_sp)))
              Proved))
          (spaces_kept k2))
  }

theorem rule_no_tab
      (m : Nat) (c : Nat) (t : Nat) (l : Bool) (b : UInt8) (n : Bool)
    : Equal Bool (is_newline b) n
      → (v : Bool)
      → Equal Bool (bool_and (is_tab b) True) v
      → (k : Bool)
      → list_all UInt8 sp_or_not_tab (emissions (byte_rule m c t l b n v k)) =
  match n {
    True ↦ λnewline. λv. λev. λk. kept_byte b (not_tab_kept b (newline_not_tab b newline));
    False ↦
      λnewline.
        λv.
          match v {
            True ↦ λev. λk. spaces_kept (tab_gap m t);
            False ↦
              λev.
                λk.
                  match k {
                    True ↦ kept_byte b (not_tab_kept b (not_of_and_true (is_tab b) ev));
                    False ↦ kept_byte b (not_tab_kept b (not_of_and_true (is_tab b) ev))
                  }
          }
  }

theorem byte_no_tab
      (tab_size : Nat) (s : ExpandState) (b : UInt8)
    : list_all UInt8 sp_or_not_tab (emissions (expand_byte False tab_size s b)) =
  match s {
    MkExpandState c t l ↦
      rule_no_tab
        (last_offset tab_size)
        c
        t
        l
        b
        (is_newline b)
        Refl
        (bool_and (is_tab b) (converts False l))
        Refl
        (is_backspace b)
  }
```

### Chunked steps

`join_from` is the part of `expand_step` after the first byte, and the part of
`expand_join_steps` after the first chunk, so both reduce to it. `glue`,
`join_emissions` and `join_next` give its two fields. `chunk_emissions` and
`chunk_next` are the two fields of `expand_chunked`, by induction on the first
chunk; `step_parts` and `step_from_parts` put them back into one step.

```ken
fn join_from
      (initial : Bool) (tab_size : Nat) (rest : List UInt8) (st : ExpandStep)
    : ExpandStep =
  match st {
    MkExpandStep e1 s1 ↦
      match expand_step initial tab_size s1 rest {
        MkExpandStep e2 s2 ↦ MkExpandStep (list_append UInt8 e1 e2) s2
      }
  }

fn glue (e1 : List UInt8) (st : ExpandStep) : ExpandStep =
  match st {
    MkExpandStep e2 s2 ↦ MkExpandStep (list_append UInt8 e1 e2) s2
  }

theorem glue_emissions
      (e1 : List UInt8) (st : ExpandStep)
    : Equal (List UInt8) (emissions (glue e1 st)) (list_append UInt8 e1 (emissions st)) =
  match st {
    MkExpandStep e2 s2 ↦ Refl
  }

theorem glue_next
      (e1 : List UInt8) (st : ExpandStep)
    : Equal ExpandState (next (glue e1 st)) (next st) =
  match st {
    MkExpandStep e2 s2 ↦ Refl
  }

theorem join_emissions
      (initial : Bool) (tab_size : Nat) (rest : List UInt8) (st : ExpandStep)
    : Equal
        (List UInt8)
        (emissions (join_from initial tab_size rest st))
        (list_append
          UInt8
          (emissions st)
          (emissions (expand_step initial tab_size (next st) rest))) =
  match st {
    MkExpandStep e1 s1 ↦ glue_emissions e1 (expand_step initial tab_size s1 rest)
  }

theorem join_next
      (initial : Bool) (tab_size : Nat) (rest : List UInt8) (st : ExpandStep)
    : Equal ExpandState
        (next (join_from initial tab_size rest st))
        (next (expand_step initial tab_size (next st) rest)) =
  match st {
    MkExpandStep e1 s1 ↦ glue_next e1 (expand_step initial tab_size s1 rest)
  }

theorem chunk_emissions
      (initial : Bool) (tab_size : Nat) (b : List UInt8) (a : List UInt8)
    : (s : ExpandState)
      → Equal
        (List UInt8)
        (emissions (expand_step initial tab_size s (list_append UInt8 a b)))
        (list_append
          UInt8
          (emissions (expand_step initial tab_size s a))
          (emissions
            (expand_step initial tab_size (next (expand_step initial tab_size s a)) b))) =
  match a {
    Nil ↦ λs. Refl;
    Cons x rest ↦
      λs.
        let
          byte = expand_byte initial tab_size s x;
          after = next byte;
          middle = expand_step initial tab_size after rest;
          tail_out = emissions (expand_step initial tab_size (next middle) b)
        in
          trans
            (List UInt8)
            (emissions (join_from initial tab_size (list_append UInt8 rest b) byte))
            (list_append UInt8 (emissions byte) (list_append UInt8 (emissions middle) tail_out))
            (list_append
              UInt8
              (emissions (join_from initial tab_size rest byte))
              (emissions
                (expand_step initial tab_size (next (join_from initial tab_size rest byte)) b)))
            (trans
              (List UInt8)
              (emissions (join_from initial tab_size (list_append UInt8 rest b) byte))
              (list_append
                UInt8
                (emissions byte)
                (emissions (expand_step initial tab_size after (list_append UInt8 rest b))))
              (list_append
                UInt8
                (emissions byte)
                (list_append UInt8 (emissions middle) tail_out))
              (join_emissions initial tab_size (list_append UInt8 rest b) byte)
              (cong
                (List UInt8)
                (List UInt8)
                (emissions (expand_step initial tab_size after (list_append UInt8 rest b)))
                (list_append UInt8 (emissions middle) tail_out)
                (list_append UInt8 (emissions byte))
                (chunk_emissions initial tab_size b rest after)))
            (trans
              (List UInt8)
              (list_append
                UInt8
                (emissions byte)
                (list_append UInt8 (emissions middle) tail_out))
              (list_append
                UInt8
                (list_append UInt8 (emissions byte) (emissions middle))
                tail_out)
              (list_append
                UInt8
                (emissions (join_from initial tab_size rest byte))
                (emissions
                  (expand_step
                    initial
                    tab_size
                    (next (join_from initial tab_size rest byte))
                    b)))
              (sym
                (List UInt8)
                (list_append
                  UInt8
                  (list_append UInt8 (emissions byte) (emissions middle))
                  tail_out)
                (list_append
                  UInt8
                  (emissions byte)
                  (list_append UInt8 (emissions middle) tail_out))
                ((proof assoc for list_append)
                  UInt8
                  (emissions byte)
                  (emissions middle)
                  tail_out))
              (append_both
                (list_append UInt8 (emissions byte) (emissions middle))
                (emissions (join_from initial tab_size rest byte))
                tail_out
                (emissions
                  (expand_step
                    initial
                    tab_size
                    (next (join_from initial tab_size rest byte))
                    b))
                (sym
                  (List UInt8)
                  (emissions (join_from initial tab_size rest byte))
                  (list_append UInt8 (emissions byte) (emissions middle))
                  (join_emissions initial tab_size rest byte))
                (cong
                  ExpandState
                  (List UInt8)
                  (next middle)
                  (next (join_from initial tab_size rest byte))
                  (λstate. emissions (expand_step initial tab_size state b))
                  (sym
                    ExpandState
                    (next (join_from initial tab_size rest byte))
                    (next middle)
                    (join_next initial tab_size rest byte)))))
  }

theorem append_both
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

theorem chunk_next
      (initial : Bool) (tab_size : Nat) (b : List UInt8) (a : List UInt8)
    : (s : ExpandState)
      → Equal ExpandState
        (next (expand_step initial tab_size s (list_append UInt8 a b)))
        (next (expand_step initial tab_size (next (expand_step initial tab_size s a)) b)) =
  match a {
    Nil ↦ λs. Refl;
    Cons x rest ↦
      λs.
        let
          byte = expand_byte initial tab_size s x;
          after = next byte;
          middle = expand_step initial tab_size after rest
        in
          trans
            ExpandState
            (next (join_from initial tab_size (list_append UInt8 rest b) byte))
            (next (expand_step initial tab_size (next middle) b))
            (next
              (expand_step initial tab_size (next (join_from initial tab_size rest byte)) b))
            (trans
              ExpandState
              (next (join_from initial tab_size (list_append UInt8 rest b) byte))
              (next (expand_step initial tab_size after (list_append UInt8 rest b)))
              (next (expand_step initial tab_size (next middle) b))
              (join_next initial tab_size (list_append UInt8 rest b) byte)
              (chunk_next initial tab_size b rest after))
            (cong
              ExpandState
              ExpandState
              (next middle)
              (next (join_from initial tab_size rest byte))
              (λstate. next (expand_step initial tab_size state b))
              (sym
                ExpandState
                (next (join_from initial tab_size rest byte))
                (next middle)
                (join_next initial tab_size rest byte)))
  }

theorem step_parts
      (st : ExpandStep)
    : Equal ExpandStep st (MkExpandStep (emissions st) (next st)) =
  match st {
    MkExpandStep e s ↦ Refl
  }

theorem step_from_parts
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
```

### Coherence

`gap_eq` identifies the gap read off the distance with the column's
`stop_gap`, by induction on the column with the one-step fact `gap_forward`.
`countdown_le` keeps the coherent distance at most `m`, and on that interval
`back_forward` undoes one forward step, which gives the BS case of
`preserves_at`. The HT case lands on a multiple of the width, where
`divides_zero` gives a zero distance.

`divides_zero` and `zero_divides` are the two directions of the bridge. A
column that is a multiple of the width has a gap that is a whole width, by
`gap_full`, and only a zero distance gives that gap. A zero distance gives a
gap of a whole width, so `c + n` is a multiple of `n`, and so is `c`.

```ken
theorem gap_forward
      (m : Nat) (t : Nat)
    : Equal Nat (tab_gap m (forward_one m t)) (gap_after (Suc m) (tab_gap m t)) =
  match t {
    Zero ↦
      match m {
        Zero ↦ Proved;
        Suc u ↦ Refl
      };
    Suc u ↦
      match u {
        Zero ↦ Refl;
        Suc w ↦ Refl
      }
  }

theorem gap_eq
      (m : Nat) (c : Nat)
    : Equal Nat (tab_gap m (countdown m c)) (stop_gap (Suc m) c) =
  match c {
    Zero ↦ Refl;
    Suc c2 ↦
      trans
        Nat
        (tab_gap m (forward_one m (countdown m c2)))
        (gap_after (Suc m) (tab_gap m (countdown m c2)))
        (gap_after (Suc m) (stop_gap (Suc m) c2))
        (gap_forward m (countdown m c2))
        (cong
          Nat
          Nat
          (tab_gap m (countdown m c2))
          (stop_gap (Suc m) c2)
          (gap_after (Suc m))
          (gap_eq m c2))
  }

theorem forward_le
      (m : Nat) (t : Nat)
    : IsTrue (leq_nat t m) → IsTrue (leq_nat (forward_one m t) m) =
  match t {
    Zero ↦ λle. (proof refl for leq_nat) m;
    Suc u ↦
      match m {
        Zero ↦ λle. absurd le;
        Suc m2 ↦ λle. leq_nat_weaken_right u m2 le
      }
  }

theorem countdown_le (m : Nat) (c : Nat) : IsTrue (leq_nat (countdown m c) m) =
  match c {
    Zero ↦ Proved;
    Suc c2 ↦ forward_le m (countdown m c2) (countdown_le m c2)
  }

theorem leq_suc_not
      (u : Nat) (m : Nat)
    : IsTrue (leq_nat (Suc u) m) → Equal Bool (leq_nat m u) False =
  match m {
    Zero ↦ λle. absurd le;
    Suc m2 ↦
      match u {
        Zero ↦ λle. Proved;
        Suc u2 ↦ λle. leq_suc_not u2 m2 le
      }
  }

theorem back_forward
      (m : Nat) (t : Nat)
    : IsTrue (leq_nat t m) → Equal Nat (back_one m (forward_one m t)) t =
  match t {
    Zero ↦
      λle.
        J
          (λv _. Equal Nat (back_pick m v) Zero)
          Proved
          (sym Bool (leq_nat m m) True ((proof refl for leq_nat) m));
    Suc u ↦
      λle.
        J
          (λv _. Equal Nat (back_pick u v) (Suc u))
          Refl
          (sym Bool (leq_nat m u) False (leq_suc_not u m le))
  }

theorem back_coherent
      (m : Nat) (c : Nat) (t : Nat)
    : Equal Nat t (countdown m c)
      → Equal Nat (back_stop m c t) (countdown m (sub c (Suc Zero))) =
  match c {
    Zero ↦ λvalid. valid;
    Suc c2 ↦
      λvalid.
        J
          (λx _. Equal Nat (back_one m x) (countdown m c2))
          (back_forward m (countdown m c2) (countdown_le m c2))
          (sym Nat t (forward_one m (countdown m c2)) valid)
  }

theorem tab_coherent
      (m : Nat) (c : Nat) (t : Nat) (valid : Equal Nat t (countdown m c))
    : Equal Nat Zero (countdown m (add c (tab_gap m t))) =
  J
    (λx _. Equal Nat Zero (countdown m (add c (tab_gap m x))))
    (J
      (λk _. Equal Nat Zero (countdown m (add c k)))
      (sym
        Nat
        (countdown m (add c (stop_gap (Suc m) c)))
        Zero
        (match gap_spec m c {
          MkGapSpec pos bound div ↦ divides_zero m (add c (stop_gap (Suc m) c)) div
        }))
      (sym Nat (tab_gap m (countdown m c)) (stop_gap (Suc m) c) (gap_eq m c)))
    (sym Nat t (countdown m c) valid)

theorem rule_coherent
      (tab_size : Nat)
      (c : Nat)
      (t : Nat)
      (l : Bool)
      (b : UInt8)
      (valid : Equal Nat t (countdown (last_offset tab_size) c))
    : (n : Bool)
      → (v : Bool)
      → (k : Bool)
      → coherent tab_size (next (byte_rule (last_offset tab_size) c t l b n v k)) =
  λn.
    match n {
      True ↦ λv. λk. Proved;
      False ↦
        λv.
          match v {
            True ↦ λk. tab_coherent (last_offset tab_size) c t valid;
            False ↦
              λk.
                match k {
                  True ↦ back_coherent (last_offset tab_size) c t valid;
                  False ↦
                    cong
                      Nat
                      Nat
                      t
                      (countdown (last_offset tab_size) c)
                      (forward_one (last_offset tab_size))
                      valid
                }
          }
    }

theorem preserves_at
      (initial : Bool) (tab_size : Nat) (b : UInt8) (s : ExpandState)
    : coherent tab_size s → coherent tab_size (next (expand_byte initial tab_size s b)) =
  match s {
    MkExpandState c t l ↦
      λvalid.
        rule_coherent
          tab_size
          c
          t
          l
          b
          valid
          (is_newline b)
          (bool_and (is_tab b) (converts initial l))
          (is_backspace b)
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

theorem add_swap (a : Nat) (b : Nat) (c : Nat) : Equal Nat (add (add a b) c) (add (add a c) b) =
  trans
    Nat
    (add (add a b) c)
    (add a (add b c))
    (add (add a c) b)
    (sym Nat (add a (add b c)) (add (add a b) c) ((proof assoc for add) a b c))
    (trans
      Nat
      (add a (add b c))
      (add a (add c b))
      (add (add a c) b)
      (cong Nat Nat (add b c) (add c b) (add a) ((proof comm for add) b c))
      ((proof assoc for add) a c b))

theorem gap_full
      (m : Nat) (g : Nat) (pos : IsTrue (lt_nat Zero g)) (bound : IsTrue (leq_nat g (Suc m)))
    : (q : Nat)
      → (q2 : Nat)
      → Equal Nat (add (mul (Suc m) q) g) (mul (Suc m) q2)
      → Equal Nat g (Suc m) =
  λq.
    match q {
      Zero ↦ λq2. λeq. only_multiple m g q2 eq pos bound;
      Suc q1 ↦
        λq2.
          match q2 {
            Zero ↦
              λeq.
                absurd
                  (J
                    (λx _. IsTrue (lt_nat Zero x))
                    pos
                    ((proof eq_zero_r for add) (add (mul (Suc m) q1) (Suc m)) g eq));
            Suc q3 ↦
              λeq.
                gap_full
                  m
                  g
                  pos
                  bound
                  q1
                  q3
                  (add_cancel_r
                    (add (mul (Suc m) q1) g)
                    (mul (Suc m) q3)
                    (Suc m)
                    (trans
                      Nat
                      (add (add (mul (Suc m) q1) g) (Suc m))
                      (add (add (mul (Suc m) q1) (Suc m)) g)
                      (mul (Suc m) (Suc q3))
                      (add_swap (mul (Suc m) q1) g (Suc m))
                      eq))
          }
    }

theorem leq_suc_self (m : Nat) : IsTrue (leq_nat (Suc m) m) → Bottom =
  match m {
    Zero ↦ λh. absurd h;
    Suc m2 ↦ λh. leq_suc_self m2 h
  }

theorem zero_of_full
      (m : Nat) (t : Nat)
    : IsTrue (leq_nat t m) → Equal Nat (tab_gap m t) (Suc m) → Equal Nat t Zero =
  match t {
    Zero ↦ λle. λfull. Proved;
    Suc u ↦ λle. λfull. absurd (leq_suc_self m (J (λx _. IsTrue (leq_nat (Suc x) m)) le full))
  }

theorem divides_zero
      (m : Nat) (x : Nat) (d : Divides (Suc m) x)
    : Equal Nat (countdown m x) Zero =
  match gap_spec m x {
    MkGapSpec pos bound div ↦
      match d {
        MkDivides q eq ↦
          match div {
            MkDivides q2 eq2 ↦
              zero_of_full
                m
                (countdown m x)
                (countdown_le m x)
                (trans
                  Nat
                  (tab_gap m (countdown m x))
                  (stop_gap (Suc m) x)
                  (Suc m)
                  (gap_eq m x)
                  (gap_full
                    m
                    (stop_gap (Suc m) x)
                    pos
                    bound
                    q
                    q2
                    (J (λy _. Equal Nat (add y (stop_gap (Suc m) x)) (mul (Suc m) q2)) eq2 eq)))
          }
      }
  }

fn cancel_multiple
      (m : Nat) (x : Nat) (q : Nat)
    : Equal Nat (add x (Suc m)) (mul (Suc m) q) → Divides (Suc m) x =
  match q {
    Zero ↦ λeq. absurd eq;
    Suc q2 ↦ λeq. MkDivides (Suc m) x q2 (add_cancel_r x (mul (Suc m) q2) (Suc m) eq)
  }

fn zero_divides
      (m : Nat) (x : Nat) (zero : Equal Nat (countdown m x) Zero)
    : Divides (Suc m) x =
  match gap_spec m x {
    MkGapSpec pos bound div ↦
      match J
        (λk _.Divides (Suc m) (add x k))
        div
        (trans
          Nat
          (stop_gap (Suc m) x)
          (tab_gap m (countdown m x))
          (Suc m)
          (sym Nat (tab_gap m (countdown m x)) (stop_gap (Suc m) x) (gap_eq m x))
          (cong Nat Nat (countdown m x) Zero (tab_gap m) zero)) {
        MkDivides q eq ↦ cancel_multiple m x q eq
      }
  }

fn stop_divides_at
      (tab_size : Nat) (s : ExpandState)
    : coherent tab_size s
      → IsTrue (expand_on_stop s)
      → Divides (expand_width tab_size) (expand_column s) =
  match s {
    MkExpandState c t l ↦
      match t {
        Zero ↦
          λvalid.
            λstop.
              zero_divides
                (last_offset tab_size)
                c
                (sym Nat Zero (countdown (last_offset tab_size) c) valid);
        Suc u ↦ λvalid. λstop. absurd stop
      }
  }

theorem divides_stop_at
      (tab_size : Nat) (s : ExpandState)
    : coherent tab_size s
      → Divides (expand_width tab_size) (expand_column s)
      → IsTrue (expand_on_stop s) =
  match s {
    MkExpandState c t l ↦
      λvalid.
        λdivides.
          J
            (λx _. IsTrue (expand_on_stop (MkExpandState c x l)))
            Proved
            (sym
              Nat
              t
              Zero
              (trans
                Nat
                t
                (countdown (last_offset tab_size) c)
                Zero
                valid
                (divides_zero (last_offset tab_size) c divides)))
  }
```

## Design notes

**The true column, not its residue.** At spacing four, columns zero and four
have the same residue, but BS then HT emits four SPs from column zero and one
from column four: BS stops at zero in the first case and steps back to three
in the second. The state therefore carries the column itself. Its size is
unbounded, but the step holds no bytes.

**Test results as arguments.** A dependent `match` on a byte comparison
refines only the occurrences written as that comparison. `byte_rule` takes
the LF, HT and BS results as arguments, and the proofs pass the computed
values to lemmas that split on a variable. The kernel never needs to compute
`uint8_to_int` on an unknown byte.

**A cached distance.** The state carries the distance to the next stop,
with zero at a stop, beside the column. An ordinary byte counts it down
in constant work and wraps to `m` when starting at a stop. A converting
HT costs work proportional to its gap and sets the distance to zero.
At a positive column, BS compares the distance with `m`: it wraps to zero
when the distance is already `m` and counts up otherwise, taking at most
work proportional to one spacing. The column is tested only to leave BS
at column zero in place. Recounting from the column on every converting HT
made a long line of tabs quadratic.
`coherent` says the cache equals `countdown` of the column, and the four
coherence laws carry that from `expand_start` through every byte and relate
the stop flag to divisibility, so a client reasons about columns without
naming the cache.

**A counting gap.** `stop_gap` and `countdown` count with the column instead
of computing a remainder. Their facts then follow by induction on the column
with one step lemma each, and need no division. Both are proof-side; the byte
rules never call them.

**The column moves in `-i` mode too.** After the first nonblank in a line
under `-i`, the column no longer affects the output before the next LF. It
still moves under rule 4, so the returned state is the same however the input
is chunked.

**Byte disjointness as premises.** The byte laws state that the byte is not
one of the other special bytes, so a client discharges those facts for its own
bytes. The package needs one such fact itself: `expand_no_tab` copies an LF,
and `newline_not_tab` proves that LF is not HT from the two integer
comparisons, through the prelude's `int_eq_sound`.

## References

- POSIX `expand` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/expand.html> —
  tab stops, the `-t` list, and backspace handling.

## Trust & derivation

1. **Spec.** Spec §80,
   [Expanding tabs to fixed stops](../../../../spec/50-stdlib/80-tab-expansion.md).
2. **Public API.** `ExpandState` and `MkExpandState`, `expand_start`,
   `expand_column`, `expand_leading`, `expand_on_stop`, `ExpandStep` and
   `MkExpandStep`, `expand_sp`, `is_tab`, `is_backspace`, `expand_byte`,
   `expand_step`, `expand_list`, `expand_bytes`, `expand_width`, `coherent`,
   the theorems `expand_newline`, `expand_backspace`, `expand_other`,
   `expand_no_tab`, `expand_chunked`, `expand_start_coherent`,
   `expand_preserves_coherence` and `expand_divides_on_stop`, and the
   functions `expand_stops` and `expand_on_stop_divides`. Every other
   declaration is private.
3. **Source map.**

   | Reader task | Section |
   |---|---|
   | Carry an expansion across chunks | [State and steps](#state-and-steps) |
   | Read the per-byte rules and the stops | [The byte rules](#the-byte-rules) |
   | Start each line from the same state | [Using it](#using-it) |
   | Read a law's proof | [Laws & proofs](#laws--proofs) |

4. **Derivation path.** Every operation is a structural recursion on built-in
   `List UInt8` or `Nat`, or a case analysis on constructors. Byte comparisons
   use the primitives `uint8_to_int` and `eq_int`, and the `Bytes` operation
   uses `bytes_to_list` and `list_to_bytes`. The package uses `is_newline`
   from `Data.Text.Lines`; `is_blank` from `Data.Text.Fold`; `Divides` and
   `MkDivides` from `Algorithm.Numeric.Gcd`; `list_append`, its `assoc`
   proof, and `list_all` from `Data.Collections.Derived`; `length` from
   `Data.Collections.List`; `add`, `mul`, `add_cancel_r` and the `assoc`,
   `comm`, `eq_zero_r`, `suc_l` and `zero_l` proofs for `add` from
   `Data.Numeric.Nat.Arithmetic`; `sub`, `lt_nat` and
   `leq_nat_weaken_right` from `Data.Numeric.Nat.Order`; `IsTrue`,
   `leq_nat` and its `refl` proof, `bool_and`, `bool_not` and `bool_or` from
   `Core.Classes.LawfulClasses`; `Both` from `Core.Logic.And`; `Or`, `Inl`
   and `Inr` from `Core.Logic.Or`; and `cong`, `sym` and `trans` from
   `Core.Logic.Transport`.
5. **`trusted_base()` delta.** **Zero.** The entry declares no postulate,
   `Axiom`, foreign declaration or primitive, and loading it leaves the
   `trusted_base()` identity set unchanged. `newline_not_tab` uses the
   prelude's `int_eq_sound`, which is already in the identity set. No law
   needs kernel conversion of `bytes_to_list` or `uint8_to_int`.
6. **Proof families.** `expand_newline`, `expand_backspace` and
   `expand_other` rest on `rule_at`. `expand_stops` rests on `rule_at`,
   `stops_tab`, `stops_of_gap`, `stops_coherent`, `gap_eq` and `gap_spec`.
   `expand_preserves_coherence` rests on `rule_coherent`, `tab_coherent`,
   `back_coherent` and `back_forward`. `expand_on_stop_divides` rests on
   `zero_divides` and `gap_full`, and `expand_divides_on_stop` on
   `zero_of_full`, `only_multiple` and `cancel_multiple`. `expand_no_tab` rests on
   `byte_no_tab`, `all_append` and `join_emissions`. `expand_chunked` rests
   on `chunk_emissions`, `chunk_next`, `join_emissions` and `join_next`.
7. **Consumers.** The coreutils `expand` client, and `Data.Text.Unexpand`,
   which runs this machine for its columns and stops.
8. **Validation.** A targeted elaborator test checks the trust identity set
   and the ten laws at their stated types, evaluates the seed's rows and its
   refused twins, and runs mutation controls for the stored column, the CR
   column and the spaces at a stop.
