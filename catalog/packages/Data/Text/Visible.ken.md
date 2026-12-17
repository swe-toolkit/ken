# Visible bytes

`Data.Text.Visible` renders bytes in the notation of `cat -v`, `cat -T` and
`cat -E`. A `VisibleMode` selects three switches: caret notation for
non-printing bytes, caret notation for tab, and a `$` before each line feed.
The stream form works on chunks and carries one bit of state, a carriage
return held back to see whether a line feed follows it.

## Contents

- [Definition](#definition)
- [Laws & proofs](#laws--proofs)
- [Trust & derivation](#trust--derivation)

## Definition

`caret_byte b` classifies `b` by its Int code. Bytes 0x20 to 0x7e stand for
themselves. A byte below 0x20 becomes `^` followed by the byte 0x40 higher,
and 0x7f becomes `^?`. A byte of 0x80 or above becomes `M-` followed by the
same low-range analysis of the byte 0x80 lower. That analysis is written once,
as `caret_seven`, so `caret_byte` does not call itself.

`visible_byte m b` applies the mode to one byte. A tab is shown in caret form
when the tab switch is on, a line feed gains a `$` before it when the end
switch is on, and any other byte is shown in caret form when the caret switch
is on. Each byte test compares Int codes through `visible_code`.

`visible_step` feeds a chunk from a state and returns the emitted bytes with
the next state. When the caret switch is off and the end switch is on, a
carriage return is held. A held carriage return followed by a line feed is
shown as `^M` before the line feed's own rendering; followed by any other
byte, it is emitted raw and that byte is processed from the cleared state.
`visible_finish` emits a still-held carriage return raw.

```ken
import Core.Classes.LawfulClasses (IsTrue, Ord_instance_Int, bool_and, bool_not, bool_or)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (concat_map, list_append)

pub data VisibleMode = MkVisibleMode Bool Bool Bool

export MkVisibleMode

pub fn caret_byte (b : UInt8) : List UInt8 = caret_split b (caret_is_high b)

pub fn visible_byte (m : VisibleMode) (b : UInt8) : List UInt8 =
  match m {
    MkVisibleMode v t e ↦
      visible_byte_case
        v
        t
        e
        b
        (visible_code b visible_ht_code)
        (visible_code b visible_lf_code)
  }

pub data VisibleState = MkVisibleState Bool

export MkVisibleState

pub const visible_start : VisibleState = MkVisibleState False

pub data VisibleStep = MkVisibleStep (List UInt8) VisibleState

export MkVisibleStep

pub fn visible_step (m : VisibleMode) (s : VisibleState) (xs : List UInt8) : VisibleStep =
  match xs {
    Nil ↦ MkVisibleStep (Nil UInt8) s;
    Cons x rest ↦ visible_glue m (visible_feed m s x) rest
  }

pub fn visible_finish (s : VisibleState) : List UInt8 =
  match s {
    MkVisibleState held ↦
      match held {
        True ↦ Cons UInt8 (int_to_uint8_raw visible_cr_code) (Nil UInt8);
        False ↦ Nil UInt8
      }
  }

pub fn visible_list (m : VisibleMode) (xs : List UInt8) : List UInt8 =
  visible_close (visible_step m visible_start xs)

pub fn visible_bytes (m : VisibleMode) (b : Bytes) : Bytes =
  list_to_bytes (visible_list m (bytes_to_list b))

fn caret_split (b : UInt8) (high : Bool) : List UInt8 =
  match high {
    True ↦ list_append UInt8 caret_meta_prefix (caret_seven (caret_low b));
    False ↦ caret_seven b
  }

fn caret_seven (b : UInt8) : List UInt8 =
  caret_seven_case b (caret_is_control b) (visible_ascii_printable b)

fn caret_seven_case (b : UInt8) (control : Bool) (printable : Bool) : List UInt8 =
  match control {
    True ↦ caret_control_form b;
    False ↦
      match printable {
        True ↦ Cons UInt8 b (Nil UInt8);
        False ↦ caret_delete_form
      }
  }

fn visible_code (b : UInt8) (n : Int) : Bool = eq_int (uint8_to_int b) n

const visible_ht_code : Int = (9 : Int)

const visible_lf_code : Int = (10 : Int)

const visible_cr_code : Int = (13 : Int)

const caret_del_code : Int = (127 : Int)

fn visible_starts_lf (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ False;
    Cons x rest ↦ visible_code x visible_lf_code
  }

fn visible_tab_form (t : Bool) (b : UInt8) : List UInt8 =
  match t {
    True ↦ caret_byte b;
    False ↦ Cons UInt8 b (Nil UInt8)
  }

fn visible_newline_form (e : Bool) (b : UInt8) : List UInt8 =
  match e {
    True ↦ Cons UInt8 (36 : UInt8) (Cons UInt8 b (Nil UInt8));
    False ↦ Cons UInt8 b (Nil UInt8)
  }

fn visible_other_form (v : Bool) (b : UInt8) : List UInt8 =
  match v {
    True ↦ caret_byte b;
    False ↦ Cons UInt8 b (Nil UInt8)
  }

fn visible_crlf_form (l : UInt8) : List UInt8 =
  Cons
    UInt8
    (94 : UInt8)
    (Cons UInt8 (77 : UInt8) (Cons UInt8 (36 : UInt8) (Cons UInt8 l (Nil UInt8))))

fn visible_byte_case
      (v : Bool) (t : Bool) (e : Bool) (b : UInt8) (tab : Bool) (newline : Bool)
    : List UInt8 =
  match tab {
    True ↦
      match t {
        True ↦ caret_byte b;
        False ↦ Cons UInt8 b (Nil UInt8)
      };
    False ↦
      match newline {
        True ↦
          match e {
            True ↦ Cons UInt8 (36 : UInt8) (Cons UInt8 b (Nil UInt8));
            False ↦ Cons UInt8 b (Nil UInt8)
          };
        False ↦
          match v {
            True ↦ caret_byte b;
            False ↦ Cons UInt8 b (Nil UInt8)
          }
      }
  }

fn visible_feed (m : VisibleMode) (s : VisibleState) (x : UInt8) : VisibleStep =
  match s {
    MkVisibleState held ↦
      match held {
        True ↦ visible_feed_held m x (visible_code x visible_lf_code);
        False ↦
          visible_feed_clear m x (bool_and (visible_cr_mode m) (visible_code x visible_cr_code))
      }
  }

fn visible_feed_held (m : VisibleMode) (x : UInt8) (newline : Bool) : VisibleStep =
  match newline {
    True ↦
      MkVisibleStep
        (Cons UInt8 (94 : UInt8) (Cons UInt8 (77 : UInt8) (visible_byte m x)))
        (MkVisibleState False);
    False ↦
      visible_prefix
        (Cons UInt8 (int_to_uint8_raw visible_cr_code) (Nil UInt8))
        (visible_feed_clear m x (bool_and (visible_cr_mode m) (visible_code x visible_cr_code)))
  }

fn visible_feed_clear (m : VisibleMode) (x : UInt8) (hold : Bool) : VisibleStep =
  match hold {
    True ↦ MkVisibleStep (Nil UInt8) (MkVisibleState True);
    False ↦ MkVisibleStep (visible_byte m x) (MkVisibleState False)
  }

fn visible_prefix (emitted : List UInt8) (later : VisibleStep) : VisibleStep =
  match later {
    MkVisibleStep more state ↦ MkVisibleStep (list_append UInt8 emitted more) state
  }

fn visible_glue (m : VisibleMode) (first : VisibleStep) (rest : List UInt8) : VisibleStep =
  match first {
    MkVisibleStep emitted state ↦ visible_prefix emitted (visible_step m state rest)
  }

fn visible_close (step : VisibleStep) : List UInt8 =
  match step {
    MkVisibleStep emitted state ↦ list_append UInt8 emitted (visible_finish state)
  }

fn visible_ascii_printable (b : UInt8) : Bool =
  bool_and (leq_int (32 : Int) (uint8_to_int b)) (leq_int (uint8_to_int b) (126 : Int))

fn visible_is_v (m : VisibleMode) : Bool =
  match m {
    MkVisibleMode v t e ↦ v
  }

fn visible_is_t (m : VisibleMode) : Bool =
  match m {
    MkVisibleMode v t e ↦ t
  }

fn visible_is_e (m : VisibleMode) : Bool =
  match m {
    MkVisibleMode v t e ↦ e
  }

fn visible_cr_mode (m : VisibleMode) : Bool =
  bool_and (bool_not (visible_is_v m)) (visible_is_e m)

fn caret_is_control (b : UInt8) : Bool = leq_int (uint8_to_int b) (31 : Int)

fn caret_is_high (b : UInt8) : Bool = leq_int (128 : Int) (uint8_to_int b)

fn caret_control_form (b : UInt8) : List UInt8 =
  Cons
    UInt8
    (94 : UInt8)
    (Cons UInt8 (int_to_uint8_raw (add_int (uint8_to_int b) (64 : Int))) (Nil UInt8))

const caret_delete_form : List UInt8 =
  Cons UInt8 (94 : UInt8) (Cons UInt8 (63 : UInt8) (Nil UInt8))

const caret_meta_prefix : List UInt8 =
  Cons UInt8 (77 : UInt8) (Cons UInt8 (45 : UInt8) (Nil UInt8))

fn caret_low (b : UInt8) : UInt8 = int_to_uint8_raw (sub_int (uint8_to_int b) (128 : Int))

fn visible_join_steps
      (m : VisibleMode) (s : VisibleState) (a : List UInt8) (b : List UInt8)
    : VisibleStep =
  match visible_step m s a {
    MkVisibleStep ea sa ↦
      match visible_step m sa b {
        MkVisibleStep eb sb ↦ MkVisibleStep (list_append UInt8 ea eb) sb
      }
  }
```

## Laws & proofs

Every proof here uses only the opaque assumptions already in the trusted base.
The caret laws exclude the other cases by `Ord Int` transitivity against the
literal bounds, which the kernel compares directly.

`caret_printable` and `caret_control` show that a printable byte stands for
itself and a control byte takes its caret form. `visible_pointwise` shows that
a mode which never holds a carriage return renders each byte independently.
`visible_empty` renders the empty input as nothing, and `visible_chunked`
shows that feeding two chunks in turn gives the result of feeding their
concatenation.

```ken
fn caret_at_least_32 (b : UInt8) : Bool = leq_int (32 : Int) (uint8_to_int b)

fn caret_at_most_126 (b : UInt8) : Bool = leq_int (uint8_to_int b) (126 : Int)

theorem visible_and_left
      (a : Bool) (c : Bool)
    : Equal Bool (bool_and a c) True → Equal Bool a True =
  match a {
    True ↦ λh. Proved;
    False ↦ λh. absurd h
  }

theorem visible_and_right
      (a : Bool) (c : Bool)
    : Equal Bool (bool_and a c) True → Equal Bool c True =
  match a {
    True ↦ λh. h;
    False ↦ λh. absurd h
  }

theorem visible_exclude
      (t : Bool)
    : (Equal Bool t True → Equal Bool False True) → Equal Bool t False =
  match t {
    True ↦ λclash. absurd (clash Proved);
    False ↦ λclash. Proved
  }

theorem caret_printable_not_high
      (b : UInt8) (upper : IsTrue (caret_at_most_126 b))
    : Equal Bool (caret_is_high b) False =
  visible_exclude
    (caret_is_high b)
    (λhigh. (Ord_instance_Int).trans (128 : Int) (uint8_to_int b) (126 : Int) high upper)

theorem caret_printable_not_control
      (b : UInt8) (lower : IsTrue (caret_at_least_32 b))
    : Equal Bool (caret_is_control b) False =
  visible_exclude
    (caret_is_control b)
    (λcontrol. (Ord_instance_Int).trans (32 : Int) (uint8_to_int b) (31 : Int) lower control)

theorem caret_control_not_high
      (b : UInt8) (low : IsTrue (caret_is_control b))
    : Equal Bool (caret_is_high b) False =
  visible_exclude
    (caret_is_high b)
    (λhigh. (Ord_instance_Int).trans (128 : Int) (uint8_to_int b) (31 : Int) high low)

theorem caret_low_half
      (b : UInt8) (not_high : Equal Bool (caret_is_high b) False)
    : Equal (List UInt8) (caret_byte b) (caret_seven b) =
  cong Bool (List UInt8) (caret_is_high b) False (λhigh. caret_split b high) not_high

pub theorem caret_printable
      (b : UInt8) (fits : IsTrue (visible_ascii_printable b))
    : Equal (List UInt8) (caret_byte b) (Cons UInt8 b (Nil UInt8)) =
  trans
    (List UInt8)
    (caret_byte b)
    (caret_seven_case b (caret_is_control b) (visible_ascii_printable b))
    (Cons UInt8 b (Nil UInt8))
    (caret_low_half
      b
      (caret_printable_not_high
        b
        (visible_and_right (caret_at_least_32 b) (caret_at_most_126 b) fits)))
    (trans
      (List UInt8)
      (caret_seven_case b (caret_is_control b) (visible_ascii_printable b))
      (caret_seven_case b False (visible_ascii_printable b))
      (Cons UInt8 b (Nil UInt8))
      (cong
        Bool
        (List UInt8)
        (caret_is_control b)
        False
        (λcontrol. caret_seven_case b control (visible_ascii_printable b))
        (caret_printable_not_control
          b
          (visible_and_left (caret_at_least_32 b) (caret_at_most_126 b) fits)))
      (cong
        Bool
        (List UInt8)
        (visible_ascii_printable b)
        True
        (λprintable. caret_seven_case b False printable)
        fits))

pub theorem caret_control
      (b : UInt8) (low : IsTrue (caret_is_control b))
    : Equal (List UInt8) (caret_byte b) (caret_control_form b) =
  trans
    (List UInt8)
    (caret_byte b)
    (caret_seven_case b (caret_is_control b) (visible_ascii_printable b))
    (caret_control_form b)
    (caret_low_half b (caret_control_not_high b low))
    (cong
      Bool
      (List UInt8)
      (caret_is_control b)
      True
      (λcontrol. caret_seven_case b control (visible_ascii_printable b))
      low)

theorem visible_pointwise_mode
      (m : VisibleMode)
    : IsTrue (bool_or (visible_is_v m) (bool_not (visible_is_e m)))
      → Equal Bool (visible_cr_mode m) False =
  match m {
    MkVisibleMode v t e ↦
      match v {
        True ↦ λpointwise. Proved;
        False ↦
          match e {
            True ↦ λpointwise. absurd pointwise;
            False ↦ λpointwise. Proved
          }
      }
  }

theorem visible_pointwise_step
      (m : VisibleMode) (quiet : Equal Bool (visible_cr_mode m) False) (xs : List UInt8)
    : Equal VisibleStep
        (visible_step m visible_start xs)
        (MkVisibleStep (concat_map UInt8 UInt8 (visible_byte m) xs) visible_start) =
  match xs {
    Nil ↦ Refl;
    Cons x rest ↦
      trans
        VisibleStep
        (visible_glue
          m
          (visible_feed_clear
            m
            x
            (bool_and (visible_cr_mode m) (visible_code x visible_cr_code)))
          rest)
        (visible_glue m (visible_feed_clear m x False) rest)
        (MkVisibleStep
          (concat_map UInt8 UInt8 (visible_byte m) (Cons UInt8 x rest))
          visible_start)
        (cong
          Bool
          VisibleStep
          (visible_cr_mode m)
          False
          (λcr.
            visible_glue
              m
              (visible_feed_clear m x (bool_and cr (visible_code x visible_cr_code)))
              rest)
          quiet)
        (cong
          VisibleStep
          VisibleStep
          (visible_step m visible_start rest)
          (MkVisibleStep (concat_map UInt8 UInt8 (visible_byte m) rest) visible_start)
          (visible_prefix (visible_byte m x))
          (visible_pointwise_step m quiet rest))
  }

pub theorem visible_pointwise
      (m : VisibleMode)
      (xs : List UInt8)
      (pointwise : IsTrue (bool_or (visible_is_v m) (bool_not (visible_is_e m))))
    : Equal (List UInt8) (visible_list m xs) (concat_map UInt8 UInt8 (visible_byte m) xs) =
  trans
    (List UInt8)
    (visible_close (visible_step m visible_start xs))
    (list_append UInt8 (concat_map UInt8 UInt8 (visible_byte m) xs) (Nil UInt8))
    (concat_map UInt8 UInt8 (visible_byte m) xs)
    (cong
      VisibleStep
      (List UInt8)
      (visible_step m visible_start xs)
      (MkVisibleStep (concat_map UInt8 UInt8 (visible_byte m) xs) visible_start)
      visible_close
      (visible_pointwise_step m (visible_pointwise_mode m pointwise) xs))
    ((proof right_unit for list_append) UInt8 (concat_map UInt8 UInt8 (visible_byte m) xs))

pub theorem visible_empty
      (m : VisibleMode)
    : Equal (List UInt8) (visible_list m (Nil UInt8)) (Nil UInt8) =
  Proved

fn visible_then (m : VisibleMode) (first : VisibleStep) (b : List UInt8) : VisibleStep =
  match first {
    MkVisibleStep ea sa ↦ visible_prefix ea (visible_step m sa b)
  }

theorem visible_prefix_nil
      (later : VisibleStep)
    : Equal VisibleStep (visible_prefix (Nil UInt8) later) later =
  match later {
    MkVisibleStep more state ↦ Refl
  }

theorem visible_prefix_prefix
      (first : List UInt8) (second : List UInt8) (later : VisibleStep)
    : Equal VisibleStep
        (visible_prefix first (visible_prefix second later))
        (visible_prefix (list_append UInt8 first second) later) =
  match later {
    MkVisibleStep more state ↦
      cong
        (List UInt8)
        VisibleStep
        (list_append UInt8 first (list_append UInt8 second more))
        (list_append UInt8 (list_append UInt8 first second) more)
        (λout. MkVisibleStep out state)
        (sym
          (List UInt8)
          (list_append UInt8 (list_append UInt8 first second) more)
          (list_append UInt8 first (list_append UInt8 second more))
          ((proof assoc for list_append) UInt8 first second more))
  }

theorem visible_prefix_then
      (m : VisibleMode) (first : List UInt8) (middle : VisibleStep) (b : List UInt8)
    : Equal VisibleStep
        (visible_prefix first (visible_then m middle b))
        (visible_then m (visible_prefix first middle) b) =
  match middle {
    MkVisibleStep emitted state ↦ visible_prefix_prefix first emitted (visible_step m state b)
  }

theorem visible_glue_then
      (m : VisibleMode)
      (rest : List UInt8)
      (b : List UInt8)
      (step_rest : (s : VisibleState)
        → Equal
        VisibleStep
        (visible_step m s (list_append UInt8 rest b))
        (visible_then m (visible_step m s rest) b))
      (first : VisibleStep)
    : Equal VisibleStep
        (visible_glue m first (list_append UInt8 rest b))
        (visible_then m (visible_glue m first rest) b) =
  match first {
    MkVisibleStep emitted state ↦
      trans
        VisibleStep
        (visible_prefix emitted (visible_step m state (list_append UInt8 rest b)))
        (visible_prefix emitted (visible_then m (visible_step m state rest) b))
        (visible_then m (visible_prefix emitted (visible_step m state rest)) b)
        (cong
          VisibleStep
          VisibleStep
          (visible_step m state (list_append UInt8 rest b))
          (visible_then m (visible_step m state rest) b)
          (visible_prefix emitted)
          (step_rest state))
        (visible_prefix_then m emitted (visible_step m state rest) b)
  }

theorem visible_step_append
      (m : VisibleMode) (b : List UInt8) (a : List UInt8)
    : (s : VisibleState)
      → Equal VisibleStep
        (visible_step m s (list_append UInt8 a b))
        (visible_then m (visible_step m s a) b) =
  match a {
    Nil ↦
      λs.
        sym
          VisibleStep
          (visible_prefix (Nil UInt8) (visible_step m s b))
          (visible_step m s b)
          (visible_prefix_nil (visible_step m s b));
    Cons x rest ↦
      λs. visible_glue_then m rest b (visible_step_append m b rest) (visible_feed m s x)
  }

pub theorem visible_chunked
      (m : VisibleMode) (s : VisibleState) (a : List UInt8) (b : List UInt8)
    : Equal VisibleStep
        (visible_step m s (list_append UInt8 a b))
        (visible_join_steps m s a b) =
  visible_step_append m b a s
```

## Trust & derivation

The package declares no primitive, postulate or opaque constant. Its proofs
use the four `Ord Int` assumptions through the imported `Ord Int` instance,
and no other trusted declaration.
