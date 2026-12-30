# `ShellEscape` — C-locale operand rendering

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The `ls` and `sha256sum` diagnostics need one C-locale spelling for an
arbitrary operand. Whether the output needs delimiters and which mode to
use depend on the whole operand, not on each byte independently. `printf`
uses the same rendering modes for `%q`, but a colon alone does not make it
quote the operand. Other messages, such as `mv: cannot stat 'a'`, quote every
name, whether it needs it or not.

## Definition

```ken
import Core.Classes.LawfulClasses (DecEq_instance_UInt8, IsTrue, bool_and, bool_not, bool_or)

import Data.Collections.Derived (contains, list_append)

import Data.Text.OperandQuote (quote_operand_byte)

pub fn shell_escape_bytes (b : Bytes) : Bytes =
  list_to_bytes (shell_escape_list (bytes_to_list b))

pub fn shell_escape_list (xs : List UInt8) : List UInt8 =
  render xs (shell_escape_needs_quote xs) (shell_escape_double xs)

pub fn shell_escape_needs_quote (xs : List UInt8) : Bool = needs_quote always_quote xs

pub fn shell_escape_operand_bytes (b : Bytes) : Bytes =
  render_operand b (shell_escape_operand_needs_quote (bytes_to_list b))

pub fn shell_escape_operand_needs_quote (xs : List UInt8) : Bool =
  needs_quote operand_always_quote xs

pub fn shell_escape_always_bytes (b : Bytes) : Bytes = always (bytes_to_list b)

fn needs_quote (triggers_quote : UInt8 → Bool) (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ True;
    Cons b rest ↦
      bool_or
        (one_of b leading_special)
        (bool_or (lone_brace b rest) (any_byte triggers_quote xs))
  }

pub fn shell_escape_double (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ False;
    Cons b rest ↦
      bool_and
        (any_byte is_tick xs)
        (bool_and
          (bool_or (one_of b leading_special) (bool_not (double_unsafe b)))
          (bool_not (any_byte double_unsafe rest)))
  }

pub fn shell_escape_body (dollar : Bool) (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ singleton tick_byte;
    Cons b rest ↦
      let control =
        shell_escape_control b
      in
        list_append
          UInt8
          (body_piece dollar b control (is_tick b))
          (shell_escape_body control rest)
  }

pub fn shell_escape_control (b : UInt8) : Bool =
  bool_not (in_interval printable_low printable_high (uint8_to_int b))

fn render_operand (b : Bytes) (needs : Bool) : Bytes =
  match needs {
    False ↦ b;
    True ↦ list_to_bytes (shell_escape_list (bytes_to_list b))
  }

fn always (xs : List UInt8) : Bytes = list_to_bytes (render xs True (shell_escape_double xs))

fn render (xs : List UInt8) (needs : Bool) (double : Bool) : List UInt8 =
  match needs {
    False ↦ xs;
    True ↦
      match double {
        True ↦ Cons UInt8 double_byte (list_append UInt8 xs (singleton double_byte));
        False ↦ Cons UInt8 tick_byte (shell_escape_body False xs)
      }
  }

fn body_piece (dollar : Bool) (b : UInt8) (control : Bool) (tick : Bool) : List UInt8 =
  match control {
    True ↦
      match dollar {
        False ↦ list_append UInt8 dollar_open (quote_operand_byte b);
        True ↦ quote_operand_byte b
      };
    False ↦
      match tick {
        True ↦ tick_escape;
        False ↦
          match dollar {
            False ↦ singleton b;
            True ↦ Cons UInt8 tick_byte (Cons UInt8 tick_byte (singleton b))
          }
      }
  }

fn lone_brace (b : UInt8) (rest : List UInt8) : Bool =
  match rest {
    Nil ↦ one_of b braces;
    Cons _ _ ↦ False
  }

fn always_quote (b : UInt8) : Bool = bool_or (shell_escape_control b) (one_of b middle_special)

fn operand_always_quote (b : UInt8) : Bool =
  match eq_int (uint8_to_int b) (58 : Int) {
    True ↦ False;
    False ↦ always_quote b
  }

fn double_unsafe (b : UInt8) : Bool =
  let n =
    uint8_to_int b
  in
    bool_not
      (bool_or
        (in_interval digit_low digit_high n)
        (bool_or
          (in_interval upper_low upper_high n)
          (bool_or (in_interval lower_low lower_high n) (one_of b double_punctuation))))

fn is_tick (b : UInt8) : Bool = eq_int (uint8_to_int b) tick_code

fn one_of (b : UInt8) (set : List UInt8) : Bool = contains UInt8 DecEq_instance_UInt8 b set

fn any_byte (accept : UInt8 → Bool) (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ False;
    Cons b rest ↦
      match accept b {
        True ↦ True;
        False ↦ any_byte accept rest
      }
  }

fn in_interval (lo : Int) (hi : Int) (n : Int) : Bool = bool_and (leq_int lo n) (leq_int n hi)

fn singleton (b : UInt8) : List UInt8 = Cons UInt8 b (Nil UInt8)

const tick_byte : UInt8 = (39 : UInt8)

const double_byte : UInt8 = (34 : UInt8)

const slash_byte : UInt8 = (92 : UInt8)

const dollar_byte : UInt8 = (36 : UInt8)

const tick_code : Int = (39 : Int)

const printable_low : Int = (32 : Int)

const printable_high : Int = (126 : Int)

const digit_low : Int = (48 : Int)

const digit_high : Int = (57 : Int)

const upper_low : Int = (65 : Int)

const upper_high : Int = (90 : Int)

const lower_low : Int = (97 : Int)

const lower_high : Int = (122 : Int)

const leading_special : List UInt8 = bytes_to_list b"#~"

const braces : List UInt8 = bytes_to_list b"{}"

const middle_special : List UInt8 = bytes_to_list b" !\"$&'()*:;<=>?[\\^`|"

const double_punctuation : List UInt8 = bytes_to_list b" '%+,-./:@]_"

const tick_escape : List UInt8 =
  Cons UInt8 tick_byte (Cons UInt8 slash_byte (Cons UInt8 tick_byte (singleton tick_byte)))

const dollar_open : List UInt8 =
  Cons UInt8 tick_byte (Cons UInt8 dollar_byte (singleton tick_byte))
```

## Using it

Use `shell_escape_bytes` at the diagnostic boundary. For example, input
bytes `69 74 27 73` render as `"it's"`, while `61 27 28 62` renders as
`'a'\''(b'`. For list-based clients, `shell_escape_list` is the same
mapping without the `Bytes` conversion. Do not evaluate the rendered
output as a command.

For `%q`, use `shell_escape_operand_bytes`: `a:b` stays bare instead of
becoming `'a:b'`. In `a:b c` the space still requires quotes, so both
functions render `'a:b c'`.

For a message that quotes every name, use `shell_escape_always_bytes`: `abc`
becomes `'abc'`, and `it's` becomes `"it's"` as before.

## Laws & proofs

The three list equations select the wrapper. The body equations describe
both open-quote states without assuming eliminators for primitive bytes.

```ken
pub theorem shell_escape_bytes_list
      (b : Bytes)
    : Equal Bytes (shell_escape_bytes b) (list_to_bytes (shell_escape_list (bytes_to_list b))) =
  Refl

theorem bare_case
      (xs : List UInt8) (needs : Bool) (double : Bool)
    : IsTrue (bool_not needs) → Equal (List UInt8) (render xs needs double) xs =
  match needs {
    True ↦ λno. absurd no;
    False ↦ λno. Refl
  }

pub theorem shell_escape_bare
      (xs : List UInt8) (bare : IsTrue (bool_not (shell_escape_needs_quote xs)))
    : Equal (List UInt8) (shell_escape_list xs) xs =
  bare_case xs (shell_escape_needs_quote xs) (shell_escape_double xs) bare

theorem double_case
      (xs : List UInt8) (needs : Bool) (double : Bool)
    : IsTrue needs
      → IsTrue double
      → Equal
        (List UInt8)
        (render xs needs double)
        (Cons UInt8 double_byte (list_append UInt8 xs (singleton double_byte))) =
  match needs {
    False ↦ λyes. λsame. absurd yes;
    True ↦
      match double {
        False ↦ λyes. λsame. absurd same;
        True ↦ λyes. λsame. Refl
      }
  }

pub theorem shell_escape_double_quoted
      (xs : List UInt8)
      (needs : IsTrue (shell_escape_needs_quote xs))
      (double : IsTrue (shell_escape_double xs))
    : Equal
        (List UInt8)
        (shell_escape_list xs)
        (Cons UInt8 double_byte (list_append UInt8 xs (singleton double_byte))) =
  double_case xs (shell_escape_needs_quote xs) (shell_escape_double xs) needs double

theorem single_case
      (xs : List UInt8) (needs : Bool) (double : Bool)
    : IsTrue needs
      → IsTrue (bool_not double)
      → Equal
        (List UInt8)
        (render xs needs double)
        (Cons UInt8 tick_byte (shell_escape_body False xs)) =
  match needs {
    False ↦ λyes. λno. absurd yes;
    True ↦
      match double {
        True ↦ λyes. λno. absurd no;
        False ↦ λyes. λno. Refl
      }
  }

pub theorem shell_escape_single_quoted
      (xs : List UInt8)
      (needs : IsTrue (shell_escape_needs_quote xs))
      (no_double : IsTrue (bool_not (shell_escape_double xs)))
    : Equal
        (List UInt8)
        (shell_escape_list xs)
        (Cons UInt8 tick_byte (shell_escape_body False xs)) =
  single_case xs (shell_escape_needs_quote xs) (shell_escape_double xs) needs no_double

pub theorem shell_escape_body_nil
      (dollar : Bool)
    : Equal (List UInt8) (shell_escape_body dollar (Nil UInt8)) (singleton tick_byte) =
  Refl

pub theorem shell_escape_body_tick
      (dollar : Bool) (rest : List UInt8)
    : Equal
        (List UInt8)
        (shell_escape_body dollar (Cons UInt8 tick_byte rest))
        (list_append UInt8 tick_escape (shell_escape_body False rest)) =
  Refl

theorem plain_case
      (b : UInt8) (rest : List UInt8) (control : Bool) (tick : Bool)
    : IsTrue (bool_not control)
      → IsTrue (bool_not tick)
      → Equal
        (List UInt8)
        (list_append UInt8 (body_piece False b control tick) (shell_escape_body control rest))
        (Cons UInt8 b (shell_escape_body False rest)) =
  match control {
    True ↦ λfits. λnot_tick. absurd fits;
    False ↦
      match tick {
        True ↦ λfits. λnot_tick. absurd not_tick;
        False ↦ λfits. λnot_tick. Refl
      }
  }

pub theorem shell_escape_body_plain
      (b : UInt8)
      (rest : List UInt8)
      (fits : IsTrue (bool_not (shell_escape_control b)))
      (not_tick : IsTrue (bool_not (eq_int (uint8_to_int b) tick_code)))
    : Equal
        (List UInt8)
        (shell_escape_body False (Cons UInt8 b rest))
        (Cons UInt8 b (shell_escape_body False rest)) =
  plain_case b rest (shell_escape_control b) (is_tick b) fits not_tick

theorem reopen_case
      (b : UInt8) (rest : List UInt8) (control : Bool) (tick : Bool)
    : IsTrue (bool_not control)
      → IsTrue (bool_not tick)
      → Equal
        (List UInt8)
        (list_append UInt8 (body_piece True b control tick) (shell_escape_body control rest))
        (Cons UInt8 tick_byte
        (Cons UInt8 tick_byte
        (Cons UInt8 b
        (shell_escape_body False rest)))) =
  match control {
    True ↦ λfits. λnot_tick. absurd fits;
    False ↦
      match tick {
        True ↦ λfits. λnot_tick. absurd not_tick;
        False ↦ λfits. λnot_tick. Refl
      }
  }

pub theorem shell_escape_body_reopen
      (b : UInt8)
      (rest : List UInt8)
      (fits : IsTrue (bool_not (shell_escape_control b)))
      (not_tick : IsTrue (bool_not (eq_int (uint8_to_int b) tick_code)))
    : Equal
        (List UInt8)
        (shell_escape_body True (Cons UInt8 b rest))
        (Cons UInt8 tick_byte
        (Cons UInt8 tick_byte
        (Cons UInt8 b
        (shell_escape_body False rest)))) =
  reopen_case b rest (shell_escape_control b) (is_tick b) fits not_tick

theorem enter_case
      (b : UInt8) (rest : List UInt8) (control : Bool)
    : IsTrue control
      → Equal
        (List UInt8)
        (list_append
          UInt8
          (body_piece False b control (is_tick b))
          (shell_escape_body control rest))
        (list_append
          UInt8
          dollar_open
          (list_append UInt8 (quote_operand_byte b) (shell_escape_body True rest))) =
  match control {
    False ↦ λyes. absurd yes;
    True ↦ λyes. Refl
  }

pub theorem shell_escape_body_enter
      (b : UInt8) (rest : List UInt8) (control : IsTrue (shell_escape_control b))
    : Equal
        (List UInt8)
        (shell_escape_body False (Cons UInt8 b rest))
        (list_append
          UInt8
          dollar_open
          (list_append UInt8 (quote_operand_byte b) (shell_escape_body True rest))) =
  enter_case b rest (shell_escape_control b) control

theorem run_case
      (b : UInt8) (rest : List UInt8) (control : Bool)
    : IsTrue control
      → Equal
        (List UInt8)
        (list_append
          UInt8
          (body_piece True b control (is_tick b))
          (shell_escape_body control rest))
        (list_append UInt8 (quote_operand_byte b) (shell_escape_body True rest)) =
  match control {
    False ↦ λyes. absurd yes;
    True ↦ λyes. Refl
  }

pub theorem shell_escape_body_run
      (b : UInt8) (rest : List UInt8) (control : IsTrue (shell_escape_control b))
    : Equal
        (List UInt8)
        (shell_escape_body True (Cons UInt8 b rest))
        (list_append UInt8 (quote_operand_byte b) (shell_escape_body True rest)) =
  run_case b rest (shell_escape_control b) control

pub theorem shell_escape_control_def
      (b : UInt8)
    : Equal Bool
        (shell_escape_control b)
        (bool_not (in_interval printable_low printable_high (uint8_to_int b))) =
  Refl
```

The `%q` laws split on the operand guard. The bare branch returns the
original `Bytes` value; the quoted branch delegates to the list renderer.

```ken
theorem operand_bare_case
      (b : Bytes) (needs : Bool)
    : IsTrue (bool_not needs) → Equal Bytes (render_operand b needs) b =
  match needs {
    True ↦ λno. absurd no;
    False ↦ λno. Refl
  }

pub proof bare for shell_escape_operand_bytes
      (b : Bytes)
      (bare : IsTrue (bool_not (shell_escape_operand_needs_quote (bytes_to_list b))))
    : Equal Bytes (shell_escape_operand_bytes b) b =
  operand_bare_case b (shell_escape_operand_needs_quote (bytes_to_list b)) bare

theorem operand_quoted_case
      (b : Bytes) (needs : Bool)
    : IsTrue needs
      → Equal Bytes
        (render_operand b needs)
        (list_to_bytes (shell_escape_list (bytes_to_list b))) =
  match needs {
    False ↦ λyes. absurd yes;
    True ↦ λyes. Refl
  }

pub proof quoted for shell_escape_operand_bytes
      (b : Bytes) (needs : IsTrue (shell_escape_operand_needs_quote (bytes_to_list b)))
    : Equal Bytes
        (shell_escape_operand_bytes b)
        (list_to_bytes (shell_escape_list (bytes_to_list b))) =
  operand_quoted_case b (shell_escape_operand_needs_quote (bytes_to_list b)) needs
```

The laws of the form that always quotes split on the double-quote guard
alone. Where `shell_escape_bytes` quotes, the two functions agree.

```ken
theorem always_double_case
      (xs : List UInt8) (double : Bool)
    : IsTrue double
      → Equal Bytes
        (list_to_bytes (render xs True double))
        (list_to_bytes
          (Cons UInt8 double_byte (list_append UInt8 xs (singleton double_byte)))) =
  match double {
    False ↦ λyes. absurd yes;
    True ↦ λyes. Refl
  }

pub proof double_quoted for shell_escape_always_bytes
      (b : Bytes) (double : IsTrue (shell_escape_double (bytes_to_list b)))
    : Equal Bytes
        (shell_escape_always_bytes b)
        (list_to_bytes
          (Cons
            UInt8
            double_byte
            (list_append UInt8 (bytes_to_list b) (singleton double_byte)))) =
  always_double_case (bytes_to_list b) (shell_escape_double (bytes_to_list b)) double

theorem always_single_case
      (xs : List UInt8) (double : Bool)
    : IsTrue (bool_not double)
      → Equal Bytes
        (list_to_bytes (render xs True double))
        (list_to_bytes (Cons UInt8 tick_byte (shell_escape_body False xs))) =
  match double {
    True ↦ λno. absurd no;
    False ↦ λno. Refl
  }

pub proof single_quoted for shell_escape_always_bytes
      (b : Bytes) (no_double : IsTrue (bool_not (shell_escape_double (bytes_to_list b))))
    : Equal Bytes
        (shell_escape_always_bytes b)
        (list_to_bytes (Cons UInt8 tick_byte (shell_escape_body False (bytes_to_list b)))) =
  always_single_case (bytes_to_list b) (shell_escape_double (bytes_to_list b)) no_double

theorem always_agrees_case
      (xs : List UInt8) (needs : Bool) (double : Bool)
    : IsTrue needs
      → Equal Bytes
        (list_to_bytes (render xs True double))
        (list_to_bytes (render xs needs double)) =
  match needs {
    False ↦ λyes. absurd yes;
    True ↦ λyes. Refl
  }

pub proof agrees for shell_escape_always_bytes
      (b : Bytes) (needs : IsTrue (shell_escape_needs_quote (bytes_to_list b)))
    : Equal Bytes (shell_escape_always_bytes b) (shell_escape_bytes b) =
  always_agrees_case
    (bytes_to_list b)
    (shell_escape_needs_quote (bytes_to_list b))
    (shell_escape_double (bytes_to_list b))
    needs
```

## Design notes

The double-quote guard requires an apostrophe and admits `#` and `~` only
as the first byte. The remaining bytes use the usual double-quote set.

The body starts with an already open quote and writes its closing delimiter.
The state passed to the recursive call is `True` precisely after a
nonprintable byte. At any printable byte the next state is ordinary single
quoting. An apostrophe uses the same transition in either state: close,
escape it, then reopen ordinary single quotes. Each step recurses once on
the tail. The escape spelling inside a control run comes from
`quote_operand_byte`, not a second table.

## References

- The [spec chapter](../../../../spec/50-stdlib/87-shell-escape-quoting.md).
- [OperandQuote](OperandQuote.ken.md), for the escape spelling of one byte.
- GNU coreutils 9.7, observed through binary diagnostic I/O and `printf`
  output with `LC_ALL=C`. NUL is a Ken extension to inputs that argv
  cannot carry.

## Trust & derivation

The package adds no trusted declaration. It uses the existing byte and
integer operations, `Bytes` adapters, and the imported spelling function.
The equations are checked in Ken. The external compatibility evidence is
finite by-value observations, not a theorem of equality to GNU.
