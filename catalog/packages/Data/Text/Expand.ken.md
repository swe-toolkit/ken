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
boundary. `expand_step` holds no bytes back: it carries only the column and
whether the line is still blank so far. `expand_chunked` proves that two steps
give the emissions and the final state of one step over the concatenation.

The byte laws `expand_newline`, `expand_backspace` and `expand_other` give the
result of each kind of byte. `expand_stops` gives the spaces for a converted
tab: at least one and at most `tab_size` of them, ending on a stop.
`expand_no_tab` says that without `-i` every emitted byte is `expand_sp` or a
byte that is not HT.

The contract is spec §80,
[Expanding tabs to fixed stops](../../../../spec/50-stdlib/80-tab-expansion.md).

## Definition

### State and steps

`MkExpandState column leading` holds the column of the next byte and whether
every byte since the last LF has been a blank. It holds no input or output
bytes. `MkExpandStep emitted next` holds one call's emissions in order and
the state to carry into the next call. `expand_start` is column zero at the
start of a line.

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

import Data.Numeric.Nat.Arithmetic (add, mul)

import Data.Numeric.Nat.Order (leq_nat_weaken_right, lt_nat, sub)

import Data.Text.Fold (is_blank)

import Data.Text.Lines (is_newline)

pub data ExpandState = MkExpandState Nat Bool

export MkExpandState

pub const expand_start : ExpandState = MkExpandState Zero True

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
    MkExpandState c l ↦
      byte_rule
        tab_size
        c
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

### The byte rules

On each byte `b` from column `c` the step applies the first rule that fits:

1. If `b` is LF, emit it and return `expand_start`.
2. If `b` is HT and converts, emit the SPs up to the next stop and move the
   column to that stop. The leading flag is unchanged.
3. If `b` is BS, emit it, move the column back one, stopping at zero, and
   clear the leading flag.
4. Otherwise emit `b`, move the column forward one, and keep the leading flag
   only if `b` is a blank.

An HT converts when `initial` is false, or when it is still in the leading
blanks of its line. Under `-i` a later HT falls to rule 4: it is copied and
counts as one column.

`stop_width` is the spacing between stops: `tab_size`, or one when
`tab_size` is zero, so zero spacing behaves as spacing one. `stop_gap n c`
is the number of SPs that an HT at column `c` emits. It counts down as the
column moves: `n` at column zero, then one less per column, and back to `n`
after it reaches one. So it is always between one and `n`, and `c` plus the
gap is always a multiple of `n`. An HT on a stop therefore emits `n` SPs, not
zero.

`byte_rule` takes the three byte tests as arguments rather than computing
them, and `expand_byte` passes in `is_newline b`, the HT test combined with
`converts`, and `is_backspace b`.

```ken
fn converts (initial : Bool) (leading : Bool) : Bool = bool_or (bool_not initial) leading

fn stop_width (tab_size : Nat) : Nat =
  match tab_size {
    Zero ↦ Suc Zero;
    Suc n ↦ Suc n
  }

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

fn expand_spaces (k : Nat) : List UInt8 =
  match k {
    Zero ↦ Nil UInt8;
    Suc k2 ↦ Cons UInt8 expand_sp (expand_spaces k2)
  }

fn tab_step (tab_size : Nat) (c : Nat) (l : Bool) : ExpandStep =
  MkExpandStep
    (expand_spaces (stop_gap (stop_width tab_size) c))
    (MkExpandState (add c (stop_gap (stop_width tab_size) c)) l)

fn byte_rule
      (tab_size : Nat)
      (c : Nat)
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
        True ↦ tab_step tab_size c l;
        False ↦
          match backspace {
            True ↦
              MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState (sub c (Suc Zero)) False);
            False ↦
              MkExpandStep
                (Cons UInt8 b (Nil UInt8))
                (MkExpandState (Suc c) (bool_and l (is_blank b)))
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

### The six laws

The three byte laws take the tests that select their rule as premises,
including the two that say the byte is not one of the other special bytes;
LF, BS and HT are distinct bytes, so the premises exclude no input. Each is
`rule_at`, which rewrites the three tests of `byte_rule` to their values.
`expand_stops` rewrites the byte to `tab_step` and reads the five parts from
the stop facts. `expand_no_tab` walks the chunk with `byte_no_tab`, and
`expand_chunked` compares the emissions and the state separately.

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
    MkExpandState c l ↦
      rule_at
        tab_size
        c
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
      (l : Bool)
      (b : UInt8)
      (backspace : IsTrue (is_backspace b))
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_tab : IsTrue (bool_not (is_tab b)))
    : Equal ExpandStep
        (expand_byte initial tab_size (MkExpandState c l) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState (sub c (Suc Zero)) False)) =
  rule_at
    tab_size
    c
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
      (l : Bool)
      (b : UInt8)
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
      (not_converted : IsTrue (bool_not (bool_and (is_tab b) (converts initial l))))
    : Equal ExpandStep
        (expand_byte initial tab_size (MkExpandState c l) b)
        (MkExpandStep
          (Cons UInt8 b (Nil UInt8))
          (MkExpandState (Suc c) (bool_and l (is_blank b)))) =
  rule_at
    tab_size
    c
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
      (l : Bool)
      (b : UInt8)
      (positive : IsTrue (lt_nat Zero tab_size))
      (tab : IsTrue (is_tab b))
      (converted : IsTrue (converts initial l))
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
    : (spaces : list_all
        UInt8
        is_expand_sp
        (emissions (expand_byte initial tab_size (MkExpandState c l) b)))
      × (at_least_one : IsTrue
          (lt_nat
            Zero
            (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c l) b)))))
      × (at_most_n : IsTrue
          (leq_nat
            (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c l) b)))
            tab_size))
      × (on_stop : Divides
          tab_size
          (add
            c
            (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c l) b)))))
      × Equal ExpandState
        (next (expand_byte initial tab_size (MkExpandState c l) b))
        (MkExpandState
          (add
            c
            (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c l) b))))
          l) =
  J
    (λst _. stops_type tab_size c l st)
    (stops_tab tab_size c l positive)
    (sym
      ExpandStep
      (expand_byte initial tab_size (MkExpandState c l) b)
      (tab_step tab_size c l)
      (rule_at
        tab_size
        c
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
      (tab_size : Nat)
      (c : Nat)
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
    : Equal ExpandStep (byte_rule tab_size c l b n1 t1 k1) (byte_rule tab_size c l b n2 t2 k2) =
  J
    (λn _.
      Equal ExpandStep (byte_rule tab_size c l b n1 t1 k1) (byte_rule tab_size c l b n t2 k2))
    (J
      (λt _.
        Equal ExpandStep (byte_rule tab_size c l b n1 t1 k1) (byte_rule tab_size c l b n1 t k2))
      (J
        (λk _.
          Equal
            ExpandStep
            (byte_rule tab_size c l b n1 t1 k1)
            (byte_rule tab_size c l b n1 t1 k))
        Refl
        ek)
      et)
    en
```

### Stops

`GapSpec n c k` holds the three facts about a gap `k` from column `c`: it is
positive, at most `n`, and `c + k` is a multiple of `n`. `gap_spec` proves
them for `stop_gap` by induction on the column, and `gap_next` is its step:
a gap of one becomes `n` and the quotient grows by one, and a larger gap
shrinks by one over the same multiple.

`expand_spaces k` has length `k` and holds only `expand_sp`. `stops_type` is
the result type of `expand_stops` for any step, `stops_of_gap` builds it for
`tab_step`, and `stops_tab` refuses zero spacing by the `positive` premise.

```ken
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
    × Equal ExpandState (next st) (MkExpandState (add c (length UInt8 (emissions st))) l)

fn stops_of_gap
      (m : Nat) (c : Nat) (l : Bool) (k : Nat) (spec : GapSpec (Suc m) c k)
    : stops_type (Suc m) c l (MkExpandStep (expand_spaces k) (MkExpandState (add c k) l)) =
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
          (λj.MkExpandState (add c j) l)
          (sym Nat (length UInt8 (expand_spaces k)) k (spaces_length k)))
  }

fn stops_tab
      (tab_size : Nat) (c : Nat) (l : Bool)
    : IsTrue (lt_nat Zero tab_size) → stops_type tab_size c l (tab_step tab_size c l) =
  match tab_size {
    Zero ↦ λpositive. absurd positive;
    Suc m ↦ λpositive. stops_of_gap m c l (stop_gap (Suc m) c) (gap_spec m c)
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
      (tab_size : Nat) (c : Nat) (l : Bool) (b : UInt8) (n : Bool)
    : Equal Bool (is_newline b) n
      → (t : Bool)
      → Equal Bool (bool_and (is_tab b) True) t
      → (k : Bool)
      → list_all UInt8 sp_or_not_tab (emissions (byte_rule tab_size c l b n t k)) =
  match n {
    True ↦ λnewline. λt. λet. λk. kept_byte b (not_tab_kept b (newline_not_tab b newline));
    False ↦
      λnewline.
        λt.
          match t {
            True ↦ λet. λk. spaces_kept (stop_gap (stop_width tab_size) c);
            False ↦
              λet.
                λk.
                  match k {
                    True ↦ kept_byte b (not_tab_kept b (not_of_and_true (is_tab b) et));
                    False ↦ kept_byte b (not_tab_kept b (not_of_and_true (is_tab b) et))
                  }
          }
  }

theorem byte_no_tab
      (tab_size : Nat) (s : ExpandState) (b : UInt8)
    : list_all UInt8 sp_or_not_tab (emissions (expand_byte False tab_size s b)) =
  match s {
    MkExpandState c l ↦
      rule_no_tab
        tab_size
        c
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

**A counting gap.** `stop_gap` counts down with the column instead of
computing a remainder. Its facts then follow by induction on the column with
one step lemma, and need no division.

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
   `ExpandStep` and `MkExpandStep`, `expand_sp`, `is_tab`, `is_backspace`,
   `expand_byte`, `expand_step`, `expand_list`, `expand_bytes`, the theorems
   `expand_newline`, `expand_backspace`, `expand_other`, `expand_no_tab` and
   `expand_chunked`, and the function `expand_stops`. Every other declaration
   is private.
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
   `Data.Collections.List`; `add`, `mul` and the `suc_l` proof for `add`
   from `Data.Numeric.Nat.Arithmetic`; `sub`, `lt_nat` and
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
   `stops_tab`, `stops_of_gap` and `gap_spec`. `expand_no_tab` rests on
   `byte_no_tab`, `all_append` and `join_emissions`. `expand_chunked` rests
   on `chunk_emissions`, `chunk_next`, `join_emissions` and `join_next`.
7. **Consumers.** The coreutils `expand` client.
8. **Validation.** A targeted elaborator test checks the trust identity set
   and the six laws at their stated types, evaluates the seed's rows and its
   refused twins, and runs mutation controls for the stored column, the CR
   column and the spaces at a stop.
