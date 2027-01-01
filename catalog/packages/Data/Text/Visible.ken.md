# Visible bytes

`Data.Text.Visible` renders bytes in the notation of `cat -v`, `cat -T` and
`cat -E`. A `VisibleMode` selects three switches: caret notation for
non-printing bytes, caret notation for tab, and a `$` before each line feed.
The stream form works on chunks and carries one bit of state, a carriage
return held back to see whether a line feed follows it.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The coreutils `cat` tool with `-v`, `-T` or `-E` shows bytes that a terminal
would otherwise hide or act on. In the C locale it works on raw bytes and
decodes nothing, so this package works on `List UInt8` and reaches `Bytes`
through the structural view `bytes_to_list`. Option parsing, file handling
and the other `cat` flags belong to the client.

A tool reads its input in bounded chunks, and one flag combination looks
ahead. Under `-E` without `-v`, a carriage return directly before a line feed
is shown as `^M`, so the renderer cannot decide a carriage return at the end
of a chunk until it sees the next byte. `visible_step` carries that one bit
between chunks, `visible_finish` releases it at the end of the stream, and
`visible_chunked` proves that two steps give the emissions and the final
state of one step over the concatenation.

The contract is spec §85,
[Visible bytes](../../../../spec/50-stdlib/85-visible-bytes.md).

## Definition

`caret_byte b` classifies `b` by its Int code. Bytes 0x20 to 0x7e stand for
themselves. A byte below 0x20 becomes `^` followed by the byte 0x40 higher,
and 0x7f becomes `^?`. A byte of 0x80 or above becomes `M-` followed by the
same low-range analysis of the byte 0x80 lower. That analysis is written once,
as `caret_seven`, so `caret_byte` does not call itself.

`MkVisibleMode v t e` sets the caret switch `v` (`-v`), the tab switch `t`
(`-T`) and the end switch `e` (`-E`). `visible_byte m b` applies the mode to
one byte. A tab is shown in caret form only when the tab switch is on, and a
line feed gains a `$` before it only when the end switch is on; the caret
switch does not touch either. Any other byte is shown in caret form when the
caret switch is on. Each byte test compares Int codes through `visible_code`.

`visible_step` feeds a chunk from a state and returns the emitted bytes with
the next state. When the caret switch is off and the end switch is on, a
carriage return is held. A held carriage return followed by a line feed is
shown as `^M` before the line feed's own rendering; followed by any other
byte, it is emitted raw and that byte is processed from the cleared state.
`visible_finish` emits a still-held carriage return raw.

The `^`, `M` and `$` marks are private constants named at every site, and a
raw carriage return is `int_to_uint8_raw visible_cr_code`; the design notes
give the reason.

```ken
import Core.Classes.LawfulClasses
  (IsTrue,
    Ord_instance_Int,
    and_true,
    bool_and,
    bool_false_of_not_true,
    bool_not,
    bool_or,
    or_left,
    or_right)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.EveryOctet (all_octets, holds_for_an_octet, is_octet)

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

const visible_caret_mark : UInt8 = (94 : UInt8)

const visible_meta_mark : UInt8 = (77 : UInt8)

const visible_end_mark : UInt8 = (36 : UInt8)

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
    True ↦ Cons UInt8 visible_end_mark (Cons UInt8 b (Nil UInt8));
    False ↦ Cons UInt8 b (Nil UInt8)
  }

fn visible_other_form (v : Bool) (b : UInt8) : List UInt8 =
  match v {
    True ↦ caret_byte b;
    False ↦ Cons UInt8 b (Nil UInt8)
  }

fn visible_crlf_form (l : UInt8) : List UInt8 =
  Cons UInt8 visible_caret_mark
  (Cons UInt8 visible_meta_mark
  (Cons UInt8 visible_end_mark
  (Cons UInt8 l
  (Nil UInt8))))

fn visible_byte_case
      (v : Bool) (t : Bool) (e : Bool) (b : UInt8) (tab : Bool) (newline : Bool)
    : List UInt8 =
  match tab {
    True ↦ visible_tab_form t b;
    False ↦
      match newline {
        True ↦ visible_newline_form e b;
        False ↦ visible_other_form v b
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
        (Cons UInt8 visible_caret_mark (Cons UInt8 visible_meta_mark (visible_byte m x)))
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
  Cons UInt8 visible_caret_mark
  (Cons UInt8 (int_to_uint8_raw (add_int (uint8_to_int b) (64 : Int)))
  (Nil UInt8))

const caret_delete_form : List UInt8 =
  Cons UInt8 visible_caret_mark (Cons UInt8 (63 : UInt8) (Nil UInt8))

const caret_meta_prefix : List UInt8 =
  Cons UInt8 visible_meta_mark (Cons UInt8 (45 : UInt8) (Nil UInt8))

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

## Using it

In the six modes that never hold a carriage return, a client may render each
byte on its own and concatenate the results. `visible_pointwise` states this,
and its mode premise computes away for a concrete mode such as `cat -v`.

```ken example
const visible_example_cat_v : VisibleMode = MkVisibleMode True False False

theorem visible_example_byte_at_a_time
      (xs : List UInt8)
    : Equal
        (List UInt8)
        (visible_list visible_example_cat_v xs)
        (concat_map UInt8 UInt8 (visible_byte visible_example_cat_v) xs) =
  visible_pointwise visible_example_cat_v xs Proved
```

The same example for `cat -E` is refused, because that mode's premise is
false: the seed's CR-stream case shows a carriage return held at a chunk
boundary and released as `^M` once the next chunk starts with a line feed. A
client in that mode carries the `VisibleState` from one `visible_step` to the
next and calls `visible_finish` once, at the end of the stream.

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

`caret_delete` spells DEL, and `caret_high` spells a high byte as `M-` and
the low byte's caret form, given the explicit premise that the low byte
fails the high test; the conversion layer does not let Ken prove that
range fact. `visible_tab`, `visible_newline` and `visible_other` fix the
per-byte cases under their code premises. `visible_crlf` renders a CR LF
pair as `^M$` and the line feed when a carriage return is held, and
`visible_unpaired` shows that a head byte which does not open a CR LF pair is
rendered on its own.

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

theorem caret_printable_not_high
      (b : UInt8) (upper : IsTrue (caret_at_most_126 b))
    : Equal Bool (caret_is_high b) False =
  bool_false_of_not_true
    (caret_is_high b)
    (λhigh.
      absurd ((Ord_instance_Int).trans (128 : Int) (uint8_to_int b) (126 : Int) high upper))

theorem caret_printable_not_control
      (b : UInt8) (lower : IsTrue (caret_at_least_32 b))
    : Equal Bool (caret_is_control b) False =
  bool_false_of_not_true
    (caret_is_control b)
    (λcontrol.
      absurd ((Ord_instance_Int).trans (32 : Int) (uint8_to_int b) (31 : Int) lower control))

theorem caret_control_not_high
      (b : UInt8) (low : IsTrue (caret_is_control b))
    : Equal Bool (caret_is_high b) False =
  bool_false_of_not_true
    (caret_is_high b)
    (λhigh. absurd ((Ord_instance_Int).trans (128 : Int) (uint8_to_int b) (31 : Int) high low))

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

theorem visible_not_true (a : Bool) : Equal Bool (bool_not a) True → Equal Bool a False =
  match a {
    True ↦ λh. absurd h;
    False ↦ λh. Proved
  }

theorem visible_and_false
      (a : Bool) (c : Bool) (hc : Equal Bool c False)
    : Equal Bool (bool_and a c) False =
  match a {
    True ↦ hc;
    False ↦ Proved
  }

theorem visible_code_value
      (b : UInt8) (k : Int) (hit : IsTrue (visible_code b k))
    : Equal Int (uint8_to_int b) k =
  int_eq_sound (uint8_to_int b) k hit

theorem visible_code_miss
      (b : UInt8)
      (k : Int)
      (j : Int)
      (hit : IsTrue (visible_code b k))
      (differ : Equal Bool (eq_int k j) False)
    : Equal Bool (visible_code b j) False =
  trans
    Bool
    (visible_code b j)
    (eq_int k j)
    False
    (cong Int Bool (uint8_to_int b) k (λn. eq_int n j) (visible_code_value b k hit))
    differ

theorem visible_lf_not_ht : Equal Bool (eq_int visible_lf_code visible_ht_code) False =
  bool_false_of_not_true
    (eq_int visible_lf_code visible_ht_code)
    (λsame. absurd (int_eq_sound visible_lf_code visible_ht_code same))

theorem visible_cr_not_ht : Equal Bool (eq_int visible_cr_code visible_ht_code) False =
  bool_false_of_not_true
    (eq_int visible_cr_code visible_ht_code)
    (λsame. absurd (int_eq_sound visible_cr_code visible_ht_code same))

theorem visible_cr_not_lf : Equal Bool (eq_int visible_cr_code visible_lf_code) False =
  bool_false_of_not_true
    (eq_int visible_cr_code visible_lf_code)
    (λsame. absurd (int_eq_sound visible_cr_code visible_lf_code same))

pub theorem caret_delete
      (b : UInt8) (del : IsTrue (visible_code b caret_del_code))
    : Equal (List UInt8) (caret_byte b) caret_delete_form =
  trans
    (List UInt8)
    (caret_byte b)
    (caret_seven b)
    caret_delete_form
    (caret_low_half
      b
      (cong
        Int
        Bool
        (uint8_to_int b)
        caret_del_code
        (λn. leq_int (128 : Int) n)
        (visible_code_value b caret_del_code del)))
    (cong
      Int
      (List UInt8)
      (uint8_to_int b)
      caret_del_code
      (λn.
        caret_seven_case
          b
          (leq_int n (31 : Int))
          (bool_and (leq_int (32 : Int) n) (leq_int n (126 : Int))))
      (visible_code_value b caret_del_code del))

pub theorem caret_high
      (b : UInt8)
      (high : IsTrue (caret_is_high b))
      (low : IsTrue (bool_not (caret_is_high (caret_low b))))
    : Equal
        (List UInt8)
        (caret_byte b)
        (list_append UInt8 caret_meta_prefix (caret_byte (caret_low b))) =
  trans
    (List UInt8)
    (caret_byte b)
    (list_append UInt8 caret_meta_prefix (caret_seven (caret_low b)))
    (list_append UInt8 caret_meta_prefix (caret_byte (caret_low b)))
    (cong Bool (List UInt8) (caret_is_high b) True (λh. caret_split b h) high)
    (sym
      (List UInt8)
      (list_append UInt8 caret_meta_prefix (caret_byte (caret_low b)))
      (list_append UInt8 caret_meta_prefix (caret_seven (caret_low b)))
      (cong
        (List UInt8)
        (List UInt8)
        (caret_byte (caret_low b))
        (caret_seven (caret_low b))
        (λw. list_append UInt8 caret_meta_prefix w)
        (caret_low_half (caret_low b) (visible_not_true (caret_is_high (caret_low b)) low))))

pub theorem visible_tab
      (m : VisibleMode) (b : UInt8) (ht : IsTrue (visible_code b visible_ht_code))
    : Equal (List UInt8) (visible_byte m b) (visible_tab_form (visible_is_t m) b) =
  match m {
    MkVisibleMode v t e ↦
      cong
        Bool
        (List UInt8)
        (visible_code b visible_ht_code)
        True
        (λtab. visible_byte_case v t e b tab (visible_code b visible_lf_code))
        ht
  }

pub theorem visible_newline
      (m : VisibleMode) (b : UInt8) (lf : IsTrue (visible_code b visible_lf_code))
    : Equal (List UInt8) (visible_byte m b) (visible_newline_form (visible_is_e m) b) =
  match m {
    MkVisibleMode v t e ↦
      trans
        (List UInt8)
        (visible_byte_case
          v
          t
          e
          b
          (visible_code b visible_ht_code)
          (visible_code b visible_lf_code))
        (visible_byte_case v t e b False (visible_code b visible_lf_code))
        (visible_newline_form e b)
        (cong
          Bool
          (List UInt8)
          (visible_code b visible_ht_code)
          False
          (λtab. visible_byte_case v t e b tab (visible_code b visible_lf_code))
          (visible_code_miss b visible_lf_code visible_ht_code lf visible_lf_not_ht))
        (cong
          Bool
          (List UInt8)
          (visible_code b visible_lf_code)
          True
          (λnewline. visible_byte_case v t e b False newline)
          lf)
  }

pub theorem visible_other
      (m : VisibleMode)
      (b : UInt8)
      (not_ht : IsTrue (bool_not (visible_code b visible_ht_code)))
      (not_lf : IsTrue (bool_not (visible_code b visible_lf_code)))
    : Equal (List UInt8) (visible_byte m b) (visible_other_form (visible_is_v m) b) =
  match m {
    MkVisibleMode v t e ↦
      trans
        (List UInt8)
        (visible_byte_case
          v
          t
          e
          b
          (visible_code b visible_ht_code)
          (visible_code b visible_lf_code))
        (visible_byte_case v t e b False (visible_code b visible_lf_code))
        (visible_other_form v b)
        (cong
          Bool
          (List UInt8)
          (visible_code b visible_ht_code)
          False
          (λtab. visible_byte_case v t e b tab (visible_code b visible_lf_code))
          (visible_not_true (visible_code b visible_ht_code) not_ht))
        (cong
          Bool
          (List UInt8)
          (visible_code b visible_lf_code)
          False
          (λnewline. visible_byte_case v t e b False newline)
          (visible_not_true (visible_code b visible_lf_code) not_lf))
  }

theorem visible_cr_mode_v
      (m : VisibleMode)
    : IsTrue (visible_cr_mode m) → Equal Bool (visible_is_v m) False =
  match m {
    MkVisibleMode v t e ↦
      match v {
        True ↦ λh. absurd h;
        False ↦ λh. Proved
      }
  }

theorem visible_cr_mode_e
      (m : VisibleMode)
    : IsTrue (visible_cr_mode m) → Equal Bool (visible_is_e m) True =
  match m {
    MkVisibleMode v t e ↦
      match v {
        True ↦ λh. absurd h;
        False ↦
          match e {
            True ↦ λh. Proved;
            False ↦ λh. absurd h
          }
      }
  }

theorem visible_close_prefix
      (emitted : List UInt8) (later : VisibleStep)
    : Equal
        (List UInt8)
        (visible_close (visible_prefix emitted later))
        (list_append UInt8 emitted (visible_close later)) =
  match later {
    MkVisibleStep more state ↦
      (proof assoc for list_append) UInt8 emitted more (visible_finish state)
  }

theorem visible_glue_prefix
      (m : VisibleMode) (emitted : List UInt8) (first : VisibleStep) (rest : List UInt8)
    : Equal VisibleStep
        (visible_glue m (visible_prefix emitted first) rest)
        (visible_prefix emitted (visible_glue m first rest)) =
  match first {
    MkVisibleStep more state ↦
      sym
        VisibleStep
        (visible_prefix emitted (visible_prefix more (visible_step m state rest)))
        (visible_prefix (list_append UInt8 emitted more) (visible_step m state rest))
        (visible_prefix_prefix emitted more (visible_step m state rest))
  }

theorem visible_cr_raw
      (x : UInt8) (cr : IsTrue (visible_code x visible_cr_code))
    : Equal UInt8 x (int_to_uint8_raw visible_cr_code) =
  trans
    UInt8
    x
    (int_to_uint8_raw (uint8_to_int x))
    (int_to_uint8_raw visible_cr_code)
    (sym UInt8 (int_to_uint8_raw (uint8_to_int x)) x (uint8_int_retract x))
    (cong
      Int
      UInt8
      (uint8_to_int x)
      visible_cr_code
      (λn. int_to_uint8_raw n)
      (visible_code_value x visible_cr_code cr))

theorem visible_cr_release
      (m : VisibleMode)
      (x : UInt8)
      (cr_mode : IsTrue (visible_cr_mode m))
      (cr : IsTrue (visible_code x visible_cr_code))
    : Equal
        (List UInt8)
        (visible_byte m x)
        (Cons UInt8 (int_to_uint8_raw visible_cr_code) (Nil UInt8)) =
  trans
    (List UInt8)
    (visible_byte m x)
    (visible_other_form (visible_is_v m) x)
    (Cons UInt8 (int_to_uint8_raw visible_cr_code) (Nil UInt8))
    (visible_other
      m
      x
      (cong
        Bool
        Bool
        (visible_code x visible_ht_code)
        False
        (λc. bool_not c)
        (visible_code_miss x visible_cr_code visible_ht_code cr visible_cr_not_ht))
      (cong
        Bool
        Bool
        (visible_code x visible_lf_code)
        False
        (λc. bool_not c)
        (visible_code_miss x visible_cr_code visible_lf_code cr visible_cr_not_lf)))
    (trans
      (List UInt8)
      (visible_other_form (visible_is_v m) x)
      (Cons UInt8 x (Nil UInt8))
      (Cons UInt8 (int_to_uint8_raw visible_cr_code) (Nil UInt8))
      (cong
        Bool
        (List UInt8)
        (visible_is_v m)
        False
        (λv. visible_other_form v x)
        (visible_cr_mode_v m cr_mode))
      (cong
        UInt8
        (List UInt8)
        x
        (int_to_uint8_raw visible_cr_code)
        (λy. Cons UInt8 y (Nil UInt8))
        (visible_cr_raw x cr)))

pub theorem visible_crlf
      (m : VisibleMode)
      (c : UInt8)
      (l : UInt8)
      (rest : List UInt8)
      (cr_mode : IsTrue (visible_cr_mode m))
      (cr : IsTrue (visible_code c visible_cr_code))
      (lf : IsTrue (visible_code l visible_lf_code))
    : Equal
        (List UInt8)
        (visible_list m (Cons UInt8 c (Cons UInt8 l rest)))
        (list_append UInt8 (visible_crlf_form l) (visible_list m rest)) =
  let
    later = visible_step m visible_start rest;
    marked = Cons UInt8 visible_caret_mark (Cons UInt8 visible_meta_mark (visible_byte m l));
    tail = visible_close later
  in
    trans
      (List UInt8)
      (visible_close
        (visible_glue
          m
          (visible_feed_clear
            m
            c
            (bool_and (visible_cr_mode m) (visible_code c visible_cr_code)))
          (Cons UInt8 l rest)))
      (visible_close
        (visible_prefix
          (Nil UInt8)
          (visible_glue m (visible_feed_held m l (visible_code l visible_lf_code)) rest)))
      (list_append UInt8 (visible_crlf_form l) tail)
      (cong
        Bool
        (List UInt8)
        (bool_and (visible_cr_mode m) (visible_code c visible_cr_code))
        True
        (λhold.
          visible_close (visible_glue m (visible_feed_clear m c hold) (Cons UInt8 l rest)))
        (and_true (visible_cr_mode m) (visible_code c visible_cr_code) cr_mode cr))
      (trans
        (List UInt8)
        (visible_close
          (visible_prefix
            (Nil UInt8)
            (visible_glue m (visible_feed_held m l (visible_code l visible_lf_code)) rest)))
        (visible_close (visible_prefix (Nil UInt8) (visible_prefix marked later)))
        (list_append UInt8 (visible_crlf_form l) tail)
        (cong
          Bool
          (List UInt8)
          (visible_code l visible_lf_code)
          True
          (λnewline.
            visible_close
              (visible_prefix
                (Nil UInt8)
                (visible_glue m (visible_feed_held m l newline) rest)))
          lf)
        (trans
          (List UInt8)
          (visible_close (visible_prefix (Nil UInt8) (visible_prefix marked later)))
          (visible_close (visible_prefix marked later))
          (list_append UInt8 (visible_crlf_form l) tail)
          (cong
            VisibleStep
            (List UInt8)
            (visible_prefix (Nil UInt8) (visible_prefix marked later))
            (visible_prefix marked later)
            visible_close
            (visible_prefix_nil (visible_prefix marked later)))
          (trans
            (List UInt8)
            (visible_close (visible_prefix marked later))
            (list_append UInt8 marked tail)
            (list_append UInt8 (visible_crlf_form l) tail)
            (visible_close_prefix marked later)
            (cong
              (List UInt8)
              (List UInt8)
              (visible_byte m l)
              (Cons UInt8 visible_end_mark (Cons UInt8 l (Nil UInt8)))
              (λw.
                Cons UInt8 visible_caret_mark
                (Cons UInt8 visible_meta_mark
                (list_append UInt8 w tail)))
              (trans
                (List UInt8)
                (visible_byte m l)
                (visible_newline_form (visible_is_e m) l)
                (Cons UInt8 visible_end_mark (Cons UInt8 l (Nil UInt8)))
                (visible_newline m l lf)
                (cong
                  Bool
                  (List UInt8)
                  (visible_is_e m)
                  True
                  (λe. visible_newline_form e l)
                  (visible_cr_mode_e m cr_mode)))))))

theorem visible_held_rest
      (m : VisibleMode) (rest : List UInt8)
    : Equal Bool (visible_starts_lf rest) False
      → Equal
        (List UInt8)
        (visible_close (visible_step m (MkVisibleState True) rest))
        (list_append
          UInt8
          (Cons UInt8 (int_to_uint8_raw visible_cr_code) (Nil UInt8))
          (visible_list m rest)) =
  match rest {
    Nil ↦ λnot_lf. Refl;
    Cons y more ↦
      λnot_lf.
        let
          released = Cons UInt8 (int_to_uint8_raw visible_cr_code) (Nil UInt8);
          fresh =
            visible_feed_clear
              m
              y
              (bool_and (visible_cr_mode m) (visible_code y visible_cr_code))
        in
          trans
            (List UInt8)
            (visible_close
              (visible_glue m (visible_feed_held m y (visible_code y visible_lf_code)) more))
            (visible_close (visible_glue m (visible_prefix released fresh) more))
            (list_append UInt8 released (visible_close (visible_glue m fresh more)))
            (cong
              Bool
              (List UInt8)
              (visible_code y visible_lf_code)
              False
              (λnewline. visible_close (visible_glue m (visible_feed_held m y newline) more))
              not_lf)
            (trans
              (List UInt8)
              (visible_close (visible_glue m (visible_prefix released fresh) more))
              (visible_close (visible_prefix released (visible_glue m fresh more)))
              (list_append UInt8 released (visible_close (visible_glue m fresh more)))
              (cong
                VisibleStep
                (List UInt8)
                (visible_glue m (visible_prefix released fresh) more)
                (visible_prefix released (visible_glue m fresh more))
                visible_close
                (visible_glue_prefix m released fresh more))
              (visible_close_prefix released (visible_glue m fresh more)))
  }

theorem visible_unpaired_lf
      (a : Bool) (s : Bool)
    : Equal Bool a True → Equal Bool (bool_not (bool_and a s)) True → Equal Bool s False =
  match a {
    True ↦ λha. λu. visible_not_true s u;
    False ↦ λha. λu. absurd ha
  }

theorem visible_unpaired_case
      (m : VisibleMode)
      (x : UInt8)
      (rest : List UInt8)
      (cr_mode : IsTrue (visible_cr_mode m))
      (unpaired : IsTrue
        (bool_not (bool_and (visible_code x visible_cr_code) (visible_starts_lf rest))))
      (hit : Bool)
    : Equal Bool (visible_code x visible_cr_code) hit
      → Equal
        (List UInt8)
        (visible_list m (Cons UInt8 x rest))
        (list_append UInt8 (visible_byte m x) (visible_list m rest)) =
  match hit {
    True ↦
      λcr.
        let
          released = Cons UInt8 (int_to_uint8_raw visible_cr_code) (Nil UInt8);
          held = visible_step m (MkVisibleState True) rest
        in
          trans
            (List UInt8)
            (visible_close
              (visible_glue
                m
                (visible_feed_clear
                  m
                  x
                  (bool_and (visible_cr_mode m) (visible_code x visible_cr_code)))
                rest))
            (visible_close (visible_prefix (Nil UInt8) held))
            (list_append UInt8 (visible_byte m x) (visible_list m rest))
            (cong
              Bool
              (List UInt8)
              (bool_and (visible_cr_mode m) (visible_code x visible_cr_code))
              True
              (λhold. visible_close (visible_glue m (visible_feed_clear m x hold) rest))
              (and_true (visible_cr_mode m) (visible_code x visible_cr_code) cr_mode cr))
            (trans
              (List UInt8)
              (visible_close (visible_prefix (Nil UInt8) held))
              (visible_close held)
              (list_append UInt8 (visible_byte m x) (visible_list m rest))
              (cong
                VisibleStep
                (List UInt8)
                (visible_prefix (Nil UInt8) held)
                held
                visible_close
                (visible_prefix_nil held))
              (trans
                (List UInt8)
                (visible_close held)
                (list_append UInt8 released (visible_list m rest))
                (list_append UInt8 (visible_byte m x) (visible_list m rest))
                (visible_held_rest
                  m
                  rest
                  (visible_unpaired_lf
                    (visible_code x visible_cr_code)
                    (visible_starts_lf rest)
                    cr
                    unpaired))
                (sym
                  (List UInt8)
                  (list_append UInt8 (visible_byte m x) (visible_list m rest))
                  (list_append UInt8 released (visible_list m rest))
                  (cong
                    (List UInt8)
                    (List UInt8)
                    (visible_byte m x)
                    released
                    (λw. list_append UInt8 w (visible_list m rest))
                    (visible_cr_release m x cr_mode cr)))));
    False ↦
      λmiss.
        trans
          (List UInt8)
          (visible_close
            (visible_glue
              m
              (visible_feed_clear
                m
                x
                (bool_and (visible_cr_mode m) (visible_code x visible_cr_code)))
              rest))
          (visible_close (visible_glue m (visible_feed_clear m x False) rest))
          (list_append UInt8 (visible_byte m x) (visible_list m rest))
          (cong
            Bool
            (List UInt8)
            (bool_and (visible_cr_mode m) (visible_code x visible_cr_code))
            False
            (λhold. visible_close (visible_glue m (visible_feed_clear m x hold) rest))
            (visible_and_false (visible_cr_mode m) (visible_code x visible_cr_code) miss))
          (visible_close_prefix (visible_byte m x) (visible_step m visible_start rest))
  }

pub theorem visible_unpaired
      (m : VisibleMode)
      (x : UInt8)
      (rest : List UInt8)
      (cr_mode : IsTrue (visible_cr_mode m))
      (unpaired : IsTrue
        (bool_not (bool_and (visible_code x visible_cr_code) (visible_starts_lf rest))))
    : Equal
        (List UInt8)
        (visible_list m (Cons UInt8 x rest))
        (list_append UInt8 (visible_byte m x) (visible_list m rest)) =
  visible_unpaired_case m x rest cr_mode unpaired (visible_code x visible_cr_code) Refl
```

`visible_line_feed` says that nothing is held back after a line feed, in any
mode and from any state. So a client may render a text line by line.
`visible_all_off` says that the mode without any switch changes nothing.

```ken
pub fn visible_kept (step : VisibleStep) : VisibleState =
  match step {
    MkVisibleStep _ state ↦ state
  }

pub theorem visible_line_feed
      (m : VisibleMode)
      (s : VisibleState)
      (b : UInt8)
      (lf : IsTrue (visible_code b visible_lf_code))
    : Equal VisibleState
        (visible_kept (visible_step m s (Cons UInt8 b (Nil UInt8))))
        visible_start =
  match s {
    MkVisibleState held ↦
      match held {
        True ↦
          cong
            Bool
            VisibleState
            (visible_code b visible_lf_code)
            True
            (λnewline.
              visible_kept (visible_glue m (visible_feed_held m b newline) (Nil UInt8)))
            lf;
        False ↦
          cong
            Bool
            VisibleState
            (bool_and (visible_cr_mode m) (visible_code b visible_cr_code))
            False
            (λhold. visible_kept (visible_glue m (visible_feed_clear m b hold) (Nil UInt8)))
            (visible_and_false
              (visible_cr_mode m)
              (visible_code b visible_cr_code)
              (visible_code_miss b visible_lf_code visible_cr_code lf visible_lf_not_cr))
      }
  }

theorem visible_lf_not_cr : Equal Bool (eq_int visible_lf_code visible_cr_code) False = Proved

pub const visible_off : VisibleMode = MkVisibleMode False False False

pub theorem visible_all_off
      (xs : List UInt8)
    : Equal (List UInt8) (visible_list visible_off xs) xs =
  trans
    (List UInt8)
    (visible_list visible_off xs)
    (concat_map UInt8 UInt8 (visible_byte visible_off) xs)
    xs
    (visible_pointwise visible_off xs Proved)
    (visible_each_off xs)

theorem visible_each_off
      (xs : List UInt8)
    : Equal (List UInt8) (concat_map UInt8 UInt8 (visible_byte visible_off) xs) xs =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      trans
        (List UInt8)
        (list_append
          UInt8
          (visible_byte visible_off x)
          (concat_map UInt8 UInt8 (visible_byte visible_off) rest))
        (Cons UInt8 x (concat_map UInt8 UInt8 (visible_byte visible_off) rest))
        (Cons UInt8 x rest)
        (cong
          (List UInt8)
          (List UInt8)
          (visible_byte visible_off x)
          (Cons UInt8 x (Nil UInt8))
          (λw. list_append UInt8 w (concat_map UInt8 UInt8 (visible_byte visible_off) rest))
          (visible_off_byte
            x
            (visible_code x visible_ht_code)
            (visible_code x visible_lf_code)))
        (cong
          (List UInt8)
          (List UInt8)
          (concat_map UInt8 UInt8 (visible_byte visible_off) rest)
          rest
          (Cons UInt8 x)
          (visible_each_off rest))
  }

theorem visible_off_byte
      (b : UInt8) (tab : Bool) (newline : Bool)
    : Equal
        (List UInt8)
        (visible_byte_case False False False b tab newline)
        (Cons UInt8 b (Nil UInt8)) =
  match tab {
    True ↦ Refl;
    False ↦
      match newline {
        True ↦ Refl;
        False ↦ Refl
      }
  }
```

`visible_under_v` says what `-v` is for. Every octet that it prints can be seen,
from the space to the tilde, or is a line feed, or a tab if `-T` is off. The
kernel does not know by itself that an unknown octet has a number from 0 to 255.
So the law asks for it. Every octet that a file can hold has such a number.

```ken
pub fn is_visible (tab : Bool) (x : UInt8) : Bool =
  bool_or
    (visible_ascii_printable x)
    (bool_or
      (visible_code x visible_lf_code)
      (bool_and (bool_not tab) (visible_code x visible_ht_code)))

pub theorem visible_under_v
      (tab : Bool) (ends : Bool) (xs : List UInt8) (octets : IsTrue (all_octets is_octet xs))
    : IsTrue (all_octets (is_visible tab) (visible_list (MkVisibleMode True tab ends) xs)) =
  trans
    Bool
    (all_octets (is_visible tab) (visible_list (MkVisibleMode True tab ends) xs))
    (all_octets
      (is_visible tab)
      (concat_map UInt8 UInt8 (visible_byte (MkVisibleMode True tab ends)) xs))
    True
    (cong
      (List UInt8)
      Bool
      (visible_list (MkVisibleMode True tab ends) xs)
      (concat_map UInt8 UInt8 (visible_byte (MkVisibleMode True tab ends)) xs)
      (all_octets (is_visible tab))
      (visible_pointwise (MkVisibleMode True tab ends) xs Proved))
    (each_under_v tab ends xs octets)

theorem each_under_v
      (tab : Bool) (ends : Bool) (xs : List UInt8)
    : IsTrue (all_octets is_octet xs)
      → IsTrue
        (all_octets
          (is_visible tab)
          (concat_map UInt8 UInt8 (visible_byte (MkVisibleMode True tab ends)) xs)) =
  match xs {
    Nil ↦ λ_. Proved;
    Cons x rest ↦
      λoctets.
        (proof joined for all_octets)
          (is_visible tab)
          (visible_byte (MkVisibleMode True tab ends) x)
          (concat_map UInt8 UInt8 (visible_byte (MkVisibleMode True tab ends)) rest)
          (byte_under_v
            tab
            ends
            x
            (visible_code x visible_ht_code)
            (visible_code x visible_lf_code)
            Refl
            Refl
            (visible_and_left (is_octet x) (all_octets is_octet rest) octets))
          (each_under_v
            tab
            ends
            rest
            (visible_and_right (is_octet x) (all_octets is_octet rest) octets))
  }

theorem byte_under_v
      (tab : Bool) (ends : Bool) (x : UInt8) (ht : Bool) (lf : Bool)
    : Equal Bool (visible_code x visible_ht_code) ht
      → Equal Bool (visible_code x visible_lf_code) lf
      → IsTrue (is_octet x)
      → IsTrue (all_octets (is_visible tab) (visible_byte_case True tab ends x ht lf)) =
  match ht {
    True ↦ λis_ht _ known. tab_under_v tab x is_ht known;
    False ↦
      match lf {
        True ↦ λ_ is_lf _. line_feed_under_v tab ends x is_lf;
        False ↦ λ_ _ known. caret_under_v tab x known
      }
  }

theorem tab_under_v
      (tab : Bool) (x : UInt8)
    : IsTrue (visible_code x visible_ht_code)
      → IsTrue (is_octet x)
      → IsTrue (all_octets (is_visible tab) (visible_tab_form tab x)) =
  match tab {
    True ↦ λ_ known. caret_under_v True x known;
    False ↦
      λis_ht _.
        one_visible
          False
          x
          (or_right
            (visible_ascii_printable x)
            (bool_or (visible_code x visible_lf_code) (visible_code x visible_ht_code))
            (or_right (visible_code x visible_lf_code) (visible_code x visible_ht_code) is_ht))
  }

theorem one_visible
      (tab : Bool) (x : UInt8) (shown : IsTrue (is_visible tab x))
    : IsTrue (all_octets (is_visible tab) (Cons UInt8 x (Nil UInt8))) =
  and_true (is_visible tab x) True shown Proved

theorem line_feed_under_v
      (tab : Bool) (ends : Bool) (x : UInt8) (is_lf : IsTrue (visible_code x visible_lf_code))
    : IsTrue (all_octets (is_visible tab) (visible_newline_form ends x)) =
  let shown =
    one_visible
      tab
      x
      (or_right
        (visible_ascii_printable x)
        (bool_or
          (visible_code x visible_lf_code)
          (bool_and (bool_not tab) (visible_code x visible_ht_code)))
        (or_left
          (visible_code x visible_lf_code)
          (bool_and (bool_not tab) (visible_code x visible_ht_code))
          is_lf))
  in
    match ends {
      True ↦ shown;
      False ↦ shown
    }

-- The kernel computes each of the 256 cases.
theorem caret_under_v
      (tab : Bool) (x : UInt8) (known : IsTrue (is_octet x))
    : IsTrue (all_octets (is_visible tab) (caret_byte x)) =
  holds_for_an_octet (λoctet. all_octets (is_visible tab) (caret_byte octet)) x Proved known
```

## Design notes

**Classify by Int code.** The kernel computes with the code of a byte that is a
literal. For an unknown byte it computes `leq_int` only once a literal stands in
the place of its code. Every byte test therefore compares `uint8_to_int b` with
an `Int` code, either by a range test or through `visible_code`. A successful
`visible_code` test gives an `Int` equality by `int_eq_sound`, and rewriting
with it lets the literal range tests compute. Two distinct codes are separated
by a `Bool` case on `eq_int`, whose `True` side gives an `Int` equality that the
kernel computes to `Bottom`.

**Shared marks.** `^`, `M` and `$` are written once each as a private constant,
and a raw carriage return is `int_to_uint8_raw visible_cr_code`. The laws
compare what the renderer emits with the forms in their statements, and both
name the same constant.

**A non-recursive caret.** `caret_byte` splits once on the high test. Its
high branch applies the shared low-range analysis, `caret_seven`, to the
byte 0x80 lower, instead of calling `caret_byte` again: recursion on an
opaque byte is not structural. `caret_high` takes the range fact that the
lowered byte fails the high test as its `low` premise, because the
conversion layer does not let Ken prove it.

**Classifier results as arguments.** A dependent `match` on a byte test
refines only the occurrences written as that test. `caret_split`,
`caret_seven_case`, `visible_byte_case`, `visible_feed_held` and
`visible_feed_clear` take test results as `Bool` arguments, so each proof
rewrites one argument with `cong` and lets the definition compute. The
per-byte cases dispatch to the forms the laws name, `visible_tab_form`,
`visible_newline_form` and `visible_other_form`; a nested `match` with the
same branches is a different term and does not convert to the form.

**One bit of state.** The state records whether a carriage return is held.
Only the mode with `-E` on and `-v` off creates one, but a supplied held
state is honoured in every mode, so `visible_step` is total over its inputs
and `visible_chunked` holds from either state.

**The bound under `-v` asks for known octets.** `visible_under_v` covers all 256
bytes as computations, by `holds_for_an_octet` of
[`Data.Binary.EveryOctet`](../Binary/EveryOctet.ken.md). For an unknown byte it
has to be given that the byte is one of them. The table is needed for
`caret_byte` only, since `visible_pointwise` takes the list apart and
`visible_byte_case` the modes.

## References

- GNU coreutils, `cat` invocation —
  <https://www.gnu.org/software/coreutils/manual/html_node/cat-invocation.html>
  — the `-v`, `-T`, `-E` flags and the `^` and `M-` notation.

## Trust & derivation

The package declares no postulate and adds nothing to the trusted base. Its
proofs use three trusted declarations that are already there: the `Ord Int`
axiom `ord_int_trans`, reached as the `trans` field of the imported
`Ord Int` instance; `int_eq_sound`, from the `Int` equality certificate; and
the conversion fact `uint8_int_retract`. The consumer is `examples/cat`.
