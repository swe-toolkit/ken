# 85. Visible rendering of bytes

> **Status: DRAFT v0 (SPEC-DATA-TEXT-VISIBLE-BYTES).** This chapter
> contracts `Data.Text.Visible`; the catalog implementation and checked
> Completion laws are a separate delivery.

`Data.Text.Visible` belongs in `catalog/packages/Data/Text/Visible.ken.md`,
beside [§78](78-byte-translation.md). It describes the pure byte rendering
behind GNU `LC_ALL=C cat -v`, `-T`, and `-E`, for a future `examples/cat`.
It does not decode UTF-8 or consult a locale. File handling, option parsing,
numbering (`-n`, `-b`), and blank-line squeezing (`-s`) are client work.

## 1. Rendering a byte

```ken
pub data VisibleMode = MkVisibleMode Bool Bool Bool
export MkVisibleMode

pub fn caret_byte (b : UInt8) : List UInt8
pub fn visible_byte (m : VisibleMode) (b : UInt8) : List UInt8
```

`MkVisibleMode v t e` stores, in that order, the nonprinting (`-v`),
tab (`-T`), and end-of-line (`-E`) flags. `True` enables a flag. SP is
`0x20`, HT is `0x09`, LF is `0x0a`, and CR is `0x0d`.

`caret_byte` has no mode. Choose exactly one of these cases:

| Input byte `b` | Output bytes |
| --- | --- |
| `0x20` through `0x7e` | `b` unchanged |
| Below `0x20` | ASCII `^`, then the byte with value `b + 0x40` |
| `0x7f` | ASCII `^?` |
| `0x80` through `0xff` | ASCII `M-`, then the non-high caret form of the byte with value `b - 0x80` |

For the high-byte case, apply the three non-high cases to the byte with
value `b - 0x80`, without recursively calling `caret_byte` on it. In that
position HT and LF take their caret forms `^I` and `^J`; neither the tab
flag nor the end flag is consulted. For example, `0x89` gives `M-^I`,
`0x8a` gives `M-^J`, and `0xa0` gives `M-` followed by SP.

`visible_byte` applies the mode to a single byte, with these cases:

| Input byte | Output bytes |
| --- | --- |
| HT | `caret_byte` of HT if `t` is on, otherwise HT |
| LF | ASCII `$` followed by LF if `e` is on, otherwise LF |
| Any other byte | `caret_byte` of that byte if `v` is on, otherwise the original byte |

For example, `-E` without `-v` leaves `0x01` and `0x89` raw. CR is an
ordinary byte in this single-byte operation. The next section handles
a CR followed by LF in the stream. Rendering is not injective: with
`-v`, literal `^A` and a single `0x01` both give `^A`. There is no
inverse or decode law.

## 2. Rendering a stream

```ken
pub data VisibleState = MkVisibleState Bool
export MkVisibleState
pub const visible_start : VisibleState = MkVisibleState False

pub data VisibleStep = MkVisibleStep (List UInt8) VisibleState
export MkVisibleStep

pub fn visible_step (m : VisibleMode) (s : VisibleState) (xs : List UInt8) : VisibleStep
pub fn visible_finish (s : VisibleState) : List UInt8
pub fn visible_list (m : VisibleMode) (xs : List UInt8) : List UInt8
pub fn visible_bytes (m : VisibleMode) (b : Bytes) : Bytes
```

`MkVisibleState True` holds back one CR; `False` holds nothing.
`MkVisibleStep emitted after` carries the bytes emitted by this chunk,
in order, and the next state. `visible_step` is a left fold starting
with the given state and no emissions. An empty chunk leaves that state
unchanged and emits nothing. For each byte, apply the following rules:

1. From a held state, if the byte is LF, emit ASCII `^M` followed by
   `visible_byte m` of LF, and clear the held state. The LF is consumed.
   Otherwise emit one raw CR, clear the state, and process the current
   byte under rule 2.
2. From a cleared state, hold a CR without emitting it exactly when
   `v` is off and `e` is on. Otherwise emit `visible_byte m` of the
   current byte and leave the state cleared.

These transitions apply to the supplied state. Starting at `visible_start`
under one fixed mode, a held state can arise only when `v` is off and
`e` is on. In that mode `b"\r\r\n"` gives `b"\r^M$\n"`, not two caret
CRs. `visible_finish` emits one raw CR if held, otherwise nothing; it
never adds LF or `$`.

`visible_list m xs` steps over `xs` from `visible_start`, then appends
`visible_finish` of the returned state to its emissions. `visible_bytes`
is `visible_list` between `bytes_to_list` and `list_to_bytes` using the
structural byte view [§37.2.6](../30-surface/37-strings-collections.md).

## 3. Client composition

Use one mode for the output stream. Set all three flags for `-A`, set
`v` and `e` for `-e`, and set `v` and `t` for `-t`. Flags may also be
enabled individually. With no flags, the bytes pass through unchanged.

Initialize with `visible_start`, emit each step's output, and pass its
state to the next chunk, including across input-file boundaries. Call
`visible_finish` once at the end of output, not at each read or file EOF.
Under `-E` alone, inputs `b"a\r"` then `b"\nb\n"` give
`b"a^M$\nb$\n"`. Finishing the first file separately instead gives
`b"a\r$\nb$\n"`. The package does not open files or handle I/O errors.

## 4. Completion laws

All thirteen public theorems below require checked proofs. The helpers
are private notation. Classify a variable byte against an `Int` code;
do not compare it to a converted `UInt8` literal. A successful
`visible_code` test supplies an `Int` equality via `int_eq_sound`.
Range tests use `leq_int` on the converted value.

```ken
const visible_ht_code : Int = (9 : Int)
const visible_lf_code : Int = (10 : Int)
const visible_cr_code : Int = (13 : Int)
const caret_del_code : Int = (127 : Int)

fn visible_code (b : UInt8) (n : Int) : Bool =
  eq_int (uint8_to_int b) n

fn visible_ascii_printable (b : UInt8) : Bool =
  bool_and (leq_int (32 : Int) (uint8_to_int b)) (leq_int (uint8_to_int b) (126 : Int))

fn visible_is_v (m : VisibleMode) : Bool =
  match m { MkVisibleMode v t e ↦ v }

fn visible_is_t (m : VisibleMode) : Bool =
  match m { MkVisibleMode v t e ↦ t }

fn visible_is_e (m : VisibleMode) : Bool =
  match m { MkVisibleMode v t e ↦ e }

fn visible_cr_mode (m : VisibleMode) : Bool =
  bool_and (bool_not (visible_is_v m)) (visible_is_e m)

fn visible_starts_lf (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ False;
    Cons x rest ↦ visible_code x visible_lf_code
  }
```

### 4.1. Byte laws

```ken
fn caret_is_control (b : UInt8) : Bool = leq_int (uint8_to_int b) (31 : Int)

fn caret_is_high (b : UInt8) : Bool = leq_int (128 : Int) (uint8_to_int b)

fn caret_control_form (b : UInt8) : List UInt8 =
  Cons UInt8 (94 : UInt8)
    (Cons UInt8 (int_to_uint8_raw (add_int (uint8_to_int b) (64 : Int))) (Nil UInt8))

const caret_delete_form : List UInt8 =
  Cons UInt8 (94 : UInt8) (Cons UInt8 (63 : UInt8) (Nil UInt8))

const caret_meta_prefix : List UInt8 =
  Cons UInt8 (77 : UInt8) (Cons UInt8 (45 : UInt8) (Nil UInt8))

fn caret_low (b : UInt8) : UInt8 =
  int_to_uint8_raw (sub_int (uint8_to_int b) (128 : Int))

pub theorem caret_printable (b : UInt8)
      (fits : IsTrue (visible_ascii_printable b))
    : Equal (List UInt8) (caret_byte b) (Cons UInt8 b (Nil UInt8))

pub theorem caret_control (b : UInt8)
      (low : IsTrue (caret_is_control b))
    : Equal (List UInt8) (caret_byte b) (caret_control_form b)

pub theorem caret_delete (b : UInt8)
      (del : IsTrue (visible_code b caret_del_code))
    : Equal (List UInt8) (caret_byte b) caret_delete_form

pub theorem caret_high (b : UInt8)
      (high : IsTrue (caret_is_high b))
      (low : IsTrue (bool_not (caret_is_high (caret_low b))))
    : Equal (List UInt8) (caret_byte b)
        (list_append UInt8 caret_meta_prefix (caret_byte (caret_low b)))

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

pub theorem visible_tab (m : VisibleMode) (b : UInt8)
      (ht : IsTrue (visible_code b visible_ht_code))
    : Equal (List UInt8) (visible_byte m b) (visible_tab_form (visible_is_t m) b)

pub theorem visible_newline (m : VisibleMode) (b : UInt8)
      (lf : IsTrue (visible_code b visible_lf_code))
    : Equal (List UInt8) (visible_byte m b) (visible_newline_form (visible_is_e m) b)

pub theorem visible_other (m : VisibleMode) (b : UInt8)
      (not_ht : IsTrue (bool_not (visible_code b visible_ht_code)))
      (not_lf : IsTrue (bool_not (visible_code b visible_lf_code)))
    : Equal (List UInt8) (visible_byte m b) (visible_other_form (visible_is_v m) b)
```

1. `caret_printable` preserves a printable payload byte.
2. `caret_control` fixes the spelling of every low control, including
   HT and LF in the caret operation.
3. `caret_delete` fixes the distinct spelling of DEL.
4. `caret_high` lets the client use the low byte's caret spelling after
   `M-` when that byte fails the high test. Under `low`, applying
   `caret_byte` to it takes the same non-high cases as the high branch
   uses after subtracting `0x80`.
5. `visible_tab` lets the client mark HT without requiring `-v`.
6. `visible_newline` lets the client mark line ends without dropping LF.
7. `visible_other` leaves other bytes raw without `-v`, and uses the
   caret operation with it.

### 4.2. Stream laws

```ken
fn visible_crlf_form (l : UInt8) : List UInt8 =
  Cons UInt8 (94 : UInt8) (Cons UInt8 (77 : UInt8) (Cons UInt8 (36 : UInt8)
    (Cons UInt8 l (Nil UInt8))))

fn visible_join_steps (m : VisibleMode) (s : VisibleState)
      (a : List UInt8) (b : List UInt8) : VisibleStep =
  match visible_step m s a {
    MkVisibleStep ea sa ↦ match visible_step m sa b {
      MkVisibleStep eb sb ↦ MkVisibleStep (list_append UInt8 ea eb) sb
    }
  }

pub theorem visible_pointwise (m : VisibleMode) (xs : List UInt8)
      (pointwise : IsTrue (bool_or (visible_is_v m) (bool_not (visible_is_e m))))
    : Equal (List UInt8) (visible_list m xs) (concat_map UInt8 UInt8 (visible_byte m) xs)

pub theorem visible_crlf (m : VisibleMode) (c : UInt8) (l : UInt8) (rest : List UInt8)
      (cr_mode : IsTrue (visible_cr_mode m))
      (cr : IsTrue (visible_code c visible_cr_code))
      (lf : IsTrue (visible_code l visible_lf_code))
    : Equal (List UInt8)
        (visible_list m (Cons UInt8 c (Cons UInt8 l rest)))
        (list_append UInt8 (visible_crlf_form l) (visible_list m rest))

pub theorem visible_unpaired (m : VisibleMode) (x : UInt8) (rest : List UInt8)
      (cr_mode : IsTrue (visible_cr_mode m))
      (unpaired : IsTrue (bool_not (bool_and (visible_code x visible_cr_code) (visible_starts_lf rest))))
    : Equal (List UInt8) (visible_list m (Cons UInt8 x rest))
        (list_append UInt8 (visible_byte m x) (visible_list m rest))

pub theorem visible_empty (m : VisibleMode)
    : Equal (List UInt8) (visible_list m (Nil UInt8)) (Nil UInt8)

pub theorem visible_chunked (m : VisibleMode) (s : VisibleState)
      (a : List UInt8) (b : List UInt8)
    : Equal VisibleStep (visible_step m s (list_append UInt8 a b)) (visible_join_steps m s a b)

pub fn is_visible (tab : Bool) (x : UInt8) : Bool =
  bool_or (visible_ascii_printable x)
    (bool_or (visible_code x visible_lf_code)
      (bool_and (bool_not tab) (visible_code x visible_ht_code)))

pub theorem visible_under_v (tab : Bool) (ends : Bool) (xs : List UInt8)
      (octets : IsTrue (all_octets is_octet xs))
    : IsTrue (all_octets (is_visible tab) (visible_list (MkVisibleMode True tab ends) xs))
```

8. `visible_pointwise` permits independent byte processing in modes
   with `v` on or `e` off.
9. `visible_crlf` fixes the `^M$` LF spelling for an adjacent CR and LF
   when `v` is off and `e` is on.
10. `visible_unpaired` lets the client account for an ordinary byte or
    unpaired CR in the same mode.
11. `visible_empty` rules out an added terminator or marker on empty input.
12. `visible_chunked` lets the client change chunk boundaries without
    changing emissions or the state presented to the next chunk. It
    applies to either initial state; it does not insert any finish.
13. `visible_under_v` bounds the output with `-v` on: every byte is
    printable ASCII, LF, or HT with `-T` off. Its premise says that each
    input byte is among the 256, in the vocabulary of
    `Data.Binary.EveryOctet`.

The byte cases cover both special bytes and all remaining bytes in
all eight modes, using their code premises. The caret cases cover
`0x00`–`0x7f` directly. For `0x80`–`0xff`, L4 reduces the spelling to
the low byte's caret form **given** `low`; it does not prove that the
converted byte is below `0x80`. The rendering rules in §1 specify the
behavior for all bytes. L8 determines the list result in six modes. In
the remaining two, L9–L11 determine it by induction on the list: the
matching pair consumes two bytes, otherwise the head consumes one byte,
and the empty case terminates the induction. The transition rules specify
the state; L12 requires composition to preserve it. This is an argument
about the coverage of the laws, not a checked catalog proof.

Distributivity of `concat_map` gives list-append compatibility from L8
in the pointwise modes. It does not give it when CR lookahead is active;
`b"\r"` and `b"\n"` separately do not render the same as `b"\r\n"`.
With `-E` off, input consisting only of printable ASCII and LF is
unchanged in all other flag settings by the byte laws and L8. Neither
corollary is an additional Completion law.

## 5. Reuse and trust

Use `concat_map` and `list_append` from `Data.Collections.Derived`, and
`IsTrue`, `bool_not`, `bool_or`, and `bool_and` from
`Core.Classes.LawfulClasses`. For the list-append
corollary, the catalog child is to make Derived's existing private
`concat_map_append` public, not add a third copy: a second private proof
already exists as `Core.Classes.EffectfulClasses.concat_map_append_distrib`.
The existing `Application.Service.Connection.visible` and `visible_text`
concern service text over `Char`, not this raw-byte renderer.

The arithmetic and conversions specify the byte values used at runtime.
In the kernel an unknown `UInt8` value is opaque. The existing `uint8_int_retract`
relates narrowing after widening, not widening after narrowing. It does
not prove that `caret_low b` falls below `0x80` after subtraction and
conversion. That range fact is the explicit `low` premise of L4, not a
consequence of `high` available from the conversion layer.

The catalog test must evaluate singleton input at all 256 byte values
in all eight flag modes. For every evaluated result with `-v` on, check
that each output byte is printable ASCII (`0x20`–`0x7e`), LF, or HT with
`-T` off. The test also compares exact output bytes in all modes. L13
states the printable-output bound for any list whose octets are known to
be among the 256. The conversion layer does not give that premise for an
unknown octet. This contract requires no new primitive, kernel change or
class, and adds no identity to `trusted_base()`.
