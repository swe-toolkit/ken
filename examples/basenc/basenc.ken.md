# `basenc`: encode or decode in base64, base32, base16, base2 and z85

`basenc --ENCODING [OPTION]... [FILE]` writes FILE as text in the named encoding, or
with `-d` reads such a text and writes the octets behind it, as GNU `basenc` 9.7
does with `LC_ALL=C`. With no FILE, or if FILE is `-`, it reads standard input.

```sh
ken run examples/basenc/basenc.ken.md -- --ENCODING [OPTION]... [FILE]
```

| Encoding | Symbols | Octets in a group | Symbols in a group |
|---|---|---|---|
| `--base64` | `A-Z a-z 0-9 + /` | 3 | 4 |
| `--base64url` | `A-Z a-z 0-9 - _` | 3 | 4 |
| `--base32` | `A-Z 2-7` | 5 | 8 |
| `--base32hex` | `0-9 A-V` | 5 | 8 |
| `--base16` | `0-9 A-F` | 1 | 2 |
| `--base2msbf` | `0 1`, highest bit first | 1 | 8 |
| `--base2lsbf` | `0 1`, lowest bit first | 1 | 8 |
| `--z85` | 85 printable characters | 4 | 5 |

- **`-w COLS`**, `--wrap=COLS`, breaks the text into lines of COLS symbols, 76
  if it is not given. `-w 0` writes one line without a newline.
- **`-d`**, `--decode`, decodes. Newlines in the text are skipped.
- **`-i`**, `--ignore-garbage`, skips everything else that is not a symbol, too,
  except `=`. In z85, where `=` is a symbol, it does not skip NUL.

The last encoding named counts. `--help` and `--version` print this tool's text and
exit.

**A bad symbol does not take back what came before it.** The octets up to it are
written, then the tool says `invalid input` and exits 1. `examples/base64` and
`examples/base32` use the catalog's strict decoders instead, which refuse the
whole text.

## Contents

1. [The program](#the-program)
2. [An encoding](#an-encoding)
3. [Encoding a group](#encoding-a-group)
4. [Decoding a group](#decoding-a-group)
5. [From octet to octet](#from-octet-to-octet)
6. [The encoder](#the-encoder)
7. [The decoder](#the-decoder)
8. [Reading and writing](#reading-and-writing)
9. [Options](#options)
10. [Messages](#messages)
11. [Exit codes](#exit-codes)
12. [Divergences from GNU](#divergences-from-gnu)
13. [Authoring findings](#authoring-findings)

## The program

The program declares `program capabilities FS ReadOnly "/" FollowWithinScope`:
it can read any file that its user can read and cannot write one, and it follows
every symbolic link. `RootExecution Allow` lets root run it. It also
[builds natively](#authoring-findings).

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Process.Exit (host_bind, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    OwnText,
    Refusal,
    ValueMustFollow,
    Valueless,
    first_operand_ends,
    letter_and_name,
    misuse,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report
  (MkPieceRule,
    PieceRule,
    Report,
    RunEnds,
    Sent,
    StillOpen,
    complain,
    finish,
    finish_early,
    no_report,
    put_piece)

import Capability.System.ErrorText (resource_error_text)

import Capability.System.IO (Again, Done, Turn)

import Capability.System.Operand
  (Fed,
    FedToEnd,
    FedToFailure,
    FedUntil,
    OperandAnswer,
    OperandRead,
    OperandUnclosed,
    OperandUnopened,
    feedOperand)

import Core.Classes.LawfulClasses (bool_and)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (list_append, map, reverse)

import Data.Text.CountText (MkSigned, signed_count)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match read_command_line (first_operand_ends env) argv {
            Err ending ↦ finish_early ReadOnly b"basenc" ending;
            Ok job ↦
              match job {
                MkJob encoding decodes ignores columns file ↦
                  match decodes {
                    False ↦ convert Writing (encoder encoding columns) cap file;
                    True ↦ convert Reading (decoder encoding ignores) cap file
                  }
              }
          }
      }
  }
```

## An encoding

Every encoding here works in the same way. A group of octets is read as one number
in base 256, and that number is written in base 64, 32, 16, 2 or 85, one symbol
for each digit.

So an encoding is a list of symbols and two lists of units. The unit of a place is
what a 1 there is worth: the three octets of a base64 group have the units 65536,
256 and 1, and its four symbols 262144, 4096, 64 and 1. The base is the number of
symbols. The two forms of base2 differ only in the order of their units.

```ken
-- Whether `=` stands for the missing symbols of a last group. The Bool says whether
-- a text cut off after an `=` still gives the octets of its last group. Without
-- filling, the octet is one that `-i` does not skip although it is no symbol.
data Filling = Unfilled UInt8 | Filled Bool

-- The symbols; the same ones in another spelling that is read too; the units
-- of the octets and of the symbols, in the order in which they are written; and
-- the filling.
data Encoding = MkEncoding Bytes Bytes (List Int) (List Int) Filling

const base64 : Encoding =
  MkEncoding
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
    b""
    (Cons Int 65536 (Cons Int 256 (Cons Int 1 (Nil Int))))
    base64_units
    (Filled True)

const base64url : Encoding =
  MkEncoding
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
    b""
    (Cons Int 65536 (Cons Int 256 (Cons Int 1 (Nil Int))))
    base64_units
    (Filled True)

const base64_units : List Int =
  Cons Int 262144 (Cons Int 4096 (Cons Int 64 (Cons Int 1 (Nil Int))))

const base32 : Encoding =
  MkEncoding b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567" b"" base32_octets base32_units (Filled False)

const base32hex : Encoding =
  MkEncoding b"0123456789ABCDEFGHIJKLMNOPQRSTUV" b"" base32_octets base32_units (Filled False)

const base32_octets : List Int =
  Cons Int 4294967296 (Cons Int 16777216 (Cons Int 65536 (Cons Int 256 (Cons Int 1 (Nil Int)))))

const base32_units : List Int =
  Cons Int 34359738368
  (Cons Int 1073741824
  (Cons Int 33554432
  (Cons Int 1048576
  (Cons Int 32768
  (Cons Int 1024
  (Cons Int 32
  (Cons Int 1
  (Nil Int))))))))

const base16 : Encoding =
  MkEncoding
    b"0123456789ABCDEF"
    b"0123456789abcdef"
    (Cons Int 1 (Nil Int))
    (Cons Int 16 (Cons Int 1 (Nil Int)))
    (Unfilled fill)

const base2msbf : Encoding =
  MkEncoding b"01" b"" (Cons Int 1 (Nil Int)) bits_from_the_highest (Unfilled fill)

const base2lsbf : Encoding =
  MkEncoding b"01" b"" (Cons Int 1 (Nil Int)) bits_from_the_lowest (Unfilled fill)

const bits_from_the_highest : List Int =
  Cons Int 128
  (Cons Int 64
  (Cons Int 32
  (Cons Int 16
  (Cons Int 8
  (Cons Int 4
  (Cons Int 2
  (Cons Int 1
  (Nil Int))))))))

const bits_from_the_lowest : List Int =
  Cons Int 1
  (Cons Int 2
  (Cons Int 4
  (Cons Int 8
  (Cons Int 16
  (Cons Int 32
  (Cons Int 64
  (Cons Int 128
  (Nil Int))))))))

const z85 : Encoding =
  MkEncoding
    b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ.-:+=^!/*?&<>()[]{}@%$#"
    b""
    (Cons Int 16777216 (Cons Int 65536 (Cons Int 256 (Cons Int 1 (Nil Int)))))
    (Cons Int 52200625 (Cons Int 614125 (Cons Int 7225 (Cons Int 85 (Cons Int 1 (Nil Int))))))
    (Unfilled 0)
```

## Encoding a group

`value` is the number of a group, with zeros for the octets that are missing, and
`last` is the unit of the last octet that is there. A symbol is written if it says
anything about these octets, so if the next higher unit is above `last`. In place
of the others stands `=`. A full group has `last` 1, and every symbol is written.

```ken
fn group_symbols (symbols : Bytes) (units : List Int) (value : Int) (last : Int) : List UInt8 =
  map
    Int
    UInt8
    (λunit. symbol_at symbols (mul_int unit (bytes_length symbols)) unit value last)
    units

fn symbol_at (symbols : Bytes) (above : Int) (unit : Int) (value : Int) (last : Int) : UInt8 =
  match leq_int above last {
    True ↦ fill;
    False ↦
      match bytes_at symbols (mod_int (div_int value unit) (bytes_length symbols)) {
        Some symbol ↦ symbol;
        -- The position is a remainder by the number of symbols.
        None ↦ fill
      }
  }

const fill : UInt8 = 61
```

## Decoding a group

Now `value` is the number of the symbols read, with zeros for the missing ones,
and `last` is the unit of the last symbol. An octet is known once every symbol
that says something about it has been read, so if its unit is not below `last`.

`is_exact` says whether a filled text could end there: at least one octet is
known, the last symbol was needed for it, and the bits left over are zero.

```ken
fn known_octets (units : List Int) (value : Int) (last : Int) : List UInt8 =
  match units {
    Nil ↦ Nil UInt8;
    Cons unit lower ↦
      match leq_int last unit {
        False ↦ Nil UInt8;
        True ↦
          Cons
            UInt8
            (int_to_uint8_raw (mod_int (div_int value unit) 256))
            (known_octets lower value last)
      }
  }

fn is_exact (base : Int) (units : List Int) (value : Int) (last : Int) : Bool =
  match units {
    Nil ↦ False;
    Cons unit lower ↦
      match leq_int last unit {
        False ↦ False;
        True ↦
          match is_exact base lower value last {
            True ↦ True;
            False ↦
              bool_and
                (eq_int (mod_int value unit) 0)
                (bool_and (below unit (mul_int last base)) (none_known lower last))
          }
      }
  }

fn none_known (units : List Int) (last : Int) : Bool =
  match units {
    Nil ↦ True;
    Cons unit _ ↦ below unit last
  }

fn below (low : Int) (high : Int) : Bool =
  match leq_int high low {
    True ↦ False;
    False ↦ True
  }

-- The unit above a group: what its number stays below. As `last` it means that
-- nothing has been read.
fn unit_above (units : List Int) : Int =
  match units {
    Nil ↦ 1;
    Cons unit _ ↦ mul_int 256 unit
  }
```

## From octet to octet

Input arrives in chunks of any length, and a group can lie across two of them. So
the encoder and the decoder are each a step that takes one octet and a state, and
gives the next state and what to write. `run` takes the steps for one chunk. The
state stays from one chunk to the next, and it is all that does.

```ken
data Moved s = MkMoved s (List UInt8)

fn run (s : Type) (step : s → UInt8 → Moved s) (state : s) (octets : List UInt8) : Moved s =
  match octets {
    Nil ↦ MkMoved s state (Nil UInt8);
    Cons octet rest ↦ run_on s step (step state octet) rest
  }

fn run_on
      (s : Type) (step : s → UInt8 → Moved s) (moved : Moved s) (octets : List UInt8)
    : Moved s =
  match moved {
    MkMoved state written ↦ after s written (run s step state octets)
  }

fn after (s : Type) (written : List UInt8) (later : Moved s) : Moved s =
  match later {
    MkMoved state more ↦ MkMoved s state (list_append UInt8 written more)
  }
```

**It does not matter where the input is cut.** `run_in_parts` says so for every
step and state: taking `xs` and `ys` in one chunk leaves the same state and writes
the same octets as taking `xs` and then `ys`.

```ken
theorem run_in_parts
      (s : Type) (step : s → UInt8 → Moved s) (state : s) (xs : List UInt8) (ys : List UInt8)
    : Equal
        (Moved s)
        (run s step state (list_append UInt8 xs ys))
        (run_on s step (run s step state xs) ys) =
  match xs {
    Nil ↦
      sym
        (Moved s)
        (after s (Nil UInt8) (run s step state ys))
        (run s step state ys)
        (after_nothing s (run s step state ys));
    Cons x rest ↦ run_on_in_parts s step (step state x) rest ys
  }

theorem run_on_in_parts
      (s : Type)
      (step : s → UInt8 → Moved s)
      (moved : Moved s)
      (xs : List UInt8)
      (ys : List UInt8)
    : Equal
        (Moved s)
        (run_on s step moved (list_append UInt8 xs ys))
        (run_on s step (run_on s step moved xs) ys) =
  match moved {
    MkMoved state written ↦
      trans
        (Moved s)
        (after s written (run s step state (list_append UInt8 xs ys)))
        (after s written (run_on s step (run s step state xs) ys))
        (run_on s step (after s written (run s step state xs)) ys)
        (cong
          (Moved s)
          (Moved s)
          (run s step state (list_append UInt8 xs ys))
          (run_on s step (run s step state xs) ys)
          (after s written)
          (run_in_parts s step state xs ys))
        (after_run_on s step written (run s step state xs) ys)
  }

theorem after_nothing
      (s : Type) (later : Moved s)
    : Equal (Moved s) (after s (Nil UInt8) later) later =
  match later {
    MkMoved state more ↦ Refl
  }

theorem after_run_on
      (s : Type)
      (step : s → UInt8 → Moved s)
      (written : List UInt8)
      (moved : Moved s)
      (octets : List UInt8)
    : Equal
        (Moved s)
        (after s written (run_on s step moved octets))
        (run_on s step (after s written moved) octets) =
  match moved {
    MkMoved state more ↦ after_twice s written more (run s step state octets)
  }

theorem after_twice
      (s : Type) (first : List UInt8) (second : List UInt8) (later : Moved s)
    : Equal
        (Moved s)
        (after s first (after s second later))
        (after s (list_append UInt8 first second) later) =
  match later {
    MkMoved state more ↦
      cong
        (List UInt8)
        (Moved s)
        (list_append UInt8 first (list_append UInt8 second more))
        (list_append UInt8 (list_append UInt8 first second) more)
        (MkMoved s state)
        (sym
          (List UInt8)
          (list_append UInt8 (list_append UInt8 first second) more)
          (list_append UInt8 first (list_append UInt8 second more))
          (list_append::assoc UInt8 first second more))
  }
```

A `Converter` holds what the encoder and the decoder have in common: how to start,
the step, whether a state has met a bad symbol, and what to write or say at the
end of the input.

```ken
data Converter s = MkConverter s (s → UInt8 → Moved s) (s → Bool) (s → Last)

-- The last octets to write, and what was wrong with the input.
data Last = MkLast (List UInt8) (Option Bytes)
```

## The encoder

```ken
-- The units of the octets that the group still needs, never empty; its number so
-- far; the unit of the last octet taken; the symbols on the line; and what waits.
data Writing = MkWriting (List Int) Int Int Int Waiting

-- The octets encoded since something was written, and their text with the last
-- group first.
data Waiting = AtOnce | Waits Int (List (List UInt8))

fn encoder (encoding : Encoding) (columns : Int) : Converter Writing =
  match encoding {
    MkEncoding _ _ octet_units _ filling ↦
      MkConverter
        Writing
        (MkWriting
          octet_units
          0
          (unit_above octet_units)
          0
          (waiting_at_first filling octet_units))
        (encode_octet encoding columns)
        (λ_. False)
        (last_symbols encoding columns)
  }

fn encode_octet
      (encoding : Encoding) (columns : Int) (state : Writing) (octet : UInt8)
    : Moved Writing =
  match encoding {
    MkEncoding symbols _ octet_units units _ ↦
      match state {
        MkWriting needed value last used waiting ↦
          match needed {
            Nil ↦ MkMoved Writing state (Nil UInt8);
            Cons unit rest ↦
              let taken : Int =
                add_int value (mul_int unit (uint8_to_int octet))
              in
                match rest {
                  Cons _ _ ↦
                    MkMoved Writing (MkWriting rest taken unit used waiting) (Nil UInt8);
                  Nil ↦
                    match in_lines columns used (group_symbols symbols units taken unit) {
                      MkMoved column text ↦
                        match passed_on waiting text {
                          MkMoved later written ↦
                            MkMoved
                              Writing
                              (MkWriting octet_units 0 (unit_above octet_units) column later)
                              written
                        }
                    }
                }
          }
      }
  }
```

**Lines.** A full line is ended only when another symbol follows, so a text that
fills its last line ends in one newline. `used` stays 0 for `-w 0`.

```ken
fn in_lines (columns : Int) (used : Int) (symbols : List UInt8) : Moved Int =
  match eq_int columns 0 {
    True ↦ MkMoved Int 0 symbols;
    False ↦ broken columns used symbols
  }

fn broken (columns : Int) (used : Int) (symbols : List UInt8) : Moved Int =
  match symbols {
    Nil ↦ MkMoved Int used (Nil UInt8);
    Cons symbol rest ↦
      match eq_int used columns {
        True ↦
          after
            Int
            (Cons UInt8 newline (Cons UInt8 symbol (Nil UInt8)))
            (broken columns 1 rest);
        False ↦ after Int (Cons UInt8 symbol (Nil UInt8)) (broken columns (add_int used 1) rest)
      }
  }

const newline : UInt8 = 10
```

**A z85 text has no filling,** so an input whose length is not a multiple of 4 is
an error. GNU finds that out before it writes the text of the last 30720 octets,
so a short input gives no text at all. The tool holds the text back in the same
way. In the other encodings no length is wrong, and each chunk is written at once.

```ken
fn waiting_at_first (filling : Filling) (octet_units : List Int) : Waiting =
  match filling {
    Filled _ ↦ AtOnce;
    Unfilled _ ↦
      match octet_units {
        Nil ↦ AtOnce;
        Cons _ lower ↦
          match lower {
            Nil ↦ AtOnce;
            Cons _ _ ↦ Waits 0 (Nil (List UInt8))
          }
      }
  }

-- `text` is that of a full group, 4 octets wherever text waits.
fn passed_on (waiting : Waiting) (text : List UInt8) : Moved Waiting =
  match waiting {
    AtOnce ↦ MkMoved Waiting AtOnce text;
    Waits octets earlier ↦
      let texts : List (List UInt8) =
        Cons (List UInt8) text earlier
      in
        match eq_int (add_int octets 4) held_octets {
          True ↦
            MkMoved Waiting (Waits 0 (Nil (List UInt8))) (joined_backwards texts (Nil UInt8));
          False ↦ MkMoved Waiting (Waits (add_int octets 4) texts) (Nil UInt8)
        }
  }

const held_octets : Int = 30720

fn joined_backwards (texts : List (List UInt8)) (later : List UInt8) : List UInt8 =
  match texts {
    Nil ↦ later;
    Cons text earlier ↦ joined_backwards earlier (list_append UInt8 text later)
  }

fn last_symbols (encoding : Encoding) (columns : Int) (state : Writing) : Last =
  match encoding {
    MkEncoding symbols _ octet_units units filling ↦
      match state {
        MkWriting _ value last used waiting ↦
          match eq_int last (unit_above octet_units) {
            True ↦ MkLast (ended_line used (still_waiting waiting)) (None Bytes);
            False ↦
              match filling {
                Unfilled _ ↦
                  MkLast
                    (Nil UInt8)
                    (Some Bytes b"invalid input (length must be multiple of 4 characters)");
                Filled _ ↦
                  match in_lines columns used (group_symbols symbols units value last) {
                    MkMoved column text ↦ MkLast (ended_line column text) (None Bytes)
                  }
              }
          }
      }
  }

fn still_waiting (waiting : Waiting) : List UInt8 =
  match waiting {
    AtOnce ↦ Nil UInt8;
    Waits _ texts ↦ joined_backwards texts (Nil UInt8)
  }

fn ended_line (used : Int) (text : List UInt8) : List UInt8 =
  match eq_int used 0 {
    True ↦ text;
    False ↦ list_append UInt8 text (Cons UInt8 newline (Nil UInt8))
  }
```

## The decoder

The decoder waits until a group has all its places, or the text ends, and then
decides:

- **All symbols.** The group gives its octets. In z85 the number can be too large,
  and then the text is invalid.
- **Symbols, and then only `=`.** In a filled encoding the group gives the octets
  that are known, and the text is valid if they are [exact](#decoding-a-group).
  Another group may follow, so `TQ==TQ==` gives `MM`.
- **Anything else.** The text is invalid. A filled encoding still gives the octets
  known from the symbols before the first bad one.
- **The text ends inside a group.** In a filled encoding the `=` may be missing,
  so `TQ` gives `M`. After some of the `=`, the text has to end in a newline:
  `TQ=` and a newline is valid, and `TQ=` alone is not. With `-i` neither is,
  since the newline is skipped like all the rest. Without the newline base64 still
  gives the known octets, and base32 gives none.

These rules are GNU's. They were compared with it on every short text over a few
symbols, and with every octet at the places of a group. [Two
differences](#divergences-from-gnu) are deliberate.

```ken
-- `Reached` holds the units of the places that the group still needs, never empty;
-- the number of its symbols; the unit of the last one; and what came after them.
data Reading = Reached (List Int) Int Int Tail | Invalid

-- What follows the symbols of a group: nothing; only `=`; or something else. The
-- Bool says that an `=` was the last thing in the text so far.
data Tail = OnlySymbols | Fills Bool | Wrong Bool

fn decoder (encoding : Encoding) (ignores : Bool) : Converter Reading =
  match encoding {
    MkEncoding symbols spelling _ _ filling ↦
      MkConverter
        Reading
        (at_a_group encoding)
        (decode_octet encoding filling (values symbols spelling) ignores)
        is_invalid
        (last_octets encoding)
  }

fn at_a_group (encoding : Encoding) : Reading =
  match encoding {
    MkEncoding _ _ octet_units units _ ↦ Reached units 0 (unit_above octet_units) OnlySymbols
  }

fn is_invalid (state : Reading) : Bool =
  match state {
    Invalid ↦ True;
    Reached _ _ _ _ ↦ False
  }

fn decode_octet
      (encoding : Encoding)
      (filling : Filling)
      (table : Bytes)
      (ignores : Bool)
      (state : Reading)
      (octet : UInt8)
    : Moved Reading =
  match state {
    Invalid ↦ MkMoved Reading Invalid (Nil UInt8);
    Reached needed value last tail ↦
      match needed {
        Nil ↦ MkMoved Reading state (Nil UInt8);
        Cons unit rest ↦
          match value_in table octet {
            Some digit ↦
              match tail {
                OnlySymbols ↦
                  placed encoding rest (add_int value (mul_int unit digit)) unit OnlySymbols;
                Fills _ ↦ placed encoding rest value last (Wrong False);
                Wrong _ ↦ placed encoding rest value last (Wrong False)
              };
            None ↦
              match counts_anyway filling octet {
                True ↦ placed encoding rest value last (with_fill filling tail);
                False ↦
                  match ignores {
                    True ↦ MkMoved Reading state (Nil UInt8);
                    False ↦
                      match octet {
                        10 ↦
                          MkMoved
                            Reading
                            (Reached needed value last (with_newline tail))
                            (Nil UInt8);
                        _ ↦ placed encoding rest value last (Wrong False)
                      }
                  }
              }
          }
      }
  }

fn counts_anyway (filling : Filling) (octet : UInt8) : Bool =
  match filling {
    Unfilled counted ↦ eq_int (uint8_to_int octet) (uint8_to_int counted);
    Filled _ ↦ eq_int (uint8_to_int octet) (uint8_to_int fill)
  }

fn with_fill (filling : Filling) (tail : Tail) : Tail =
  match filling {
    Unfilled _ ↦ Wrong True;
    Filled _ ↦
      match tail {
        OnlySymbols ↦ Fills True;
        Fills _ ↦ Fills True;
        Wrong _ ↦ Wrong True
      }
  }

fn with_newline (tail : Tail) : Tail =
  match tail {
    OnlySymbols ↦ OnlySymbols;
    Fills _ ↦ Fills False;
    Wrong _ ↦ Wrong False
  }

-- One more place of the group is taken. After the last one the group is decided.
fn placed
      (encoding : Encoding) (needed : List Int) (value : Int) (last : Int) (tail : Tail)
    : Moved Reading =
  match needed {
    Cons _ _ ↦ MkMoved Reading (Reached needed value last tail) (Nil UInt8);
    Nil ↦
      match decided encoding value last tail {
        MkMoved good octets ↦
          match good {
            True ↦ MkMoved Reading (at_a_group encoding) octets;
            False ↦ MkMoved Reading Invalid octets
          }
      }
  }

-- Whether a group with all its places is valid, and its octets.
fn decided (encoding : Encoding) (value : Int) (last : Int) (tail : Tail) : Moved Bool =
  match encoding {
    MkEncoding symbols _ octet_units _ filling ↦
      match tail {
        OnlySymbols ↦
          match below value (unit_above octet_units) {
            True ↦ MkMoved Bool True (known_octets octet_units value 1);
            False ↦ nothing_valid
          };
        Fills _ ↦ short_group encoding value last;
        Wrong _ ↦
          match short_group encoding value last {
            MkMoved _ octets ↦ MkMoved Bool False octets
          }
      }
  }

const nothing_valid : Moved Bool = MkMoved Bool False (Nil UInt8)

-- A group with fewer symbols than places.
fn short_group (encoding : Encoding) (value : Int) (last : Int) : Moved Bool =
  match encoding {
    MkEncoding symbols _ octet_units _ filling ↦
      match filling {
        Unfilled _ ↦ nothing_valid;
        Filled _ ↦
          MkMoved
            Bool
            (is_exact (bytes_length symbols) octet_units value last)
            (known_octets octet_units value last)
      }
  }
```

At the end of the input a group can be unfinished:

```ken
fn last_octets (encoding : Encoding) (state : Reading) : Last =
  match state {
    Invalid ↦ MkLast (Nil UInt8) (Some Bytes b"invalid input");
    Reached _ value last tail ↦
      match cut_short encoding value last tail {
        MkMoved good octets ↦
          match good {
            True ↦ MkLast octets (None Bytes);
            False ↦ MkLast octets (Some Bytes b"invalid input")
          }
      }
  }

fn cut_short (encoding : Encoding) (value : Int) (last : Int) (tail : Tail) : Moved Bool =
  match encoding {
    MkEncoding _ _ octet_units _ filling ↦
      match tail {
        OnlySymbols ↦
          match eq_int last (unit_above octet_units) {
            True ↦ MkMoved Bool True (Nil UInt8);
            False ↦ short_group encoding value last
          };
        Fills after_fill ↦
          match after_fill {
            False ↦ decided encoding value last tail;
            True ↦ cut_after_fill encoding value last
          };
        Wrong after_fill ↦
          match after_fill {
            False ↦ decided encoding value last tail;
            True ↦ cut_after_fill encoding value last
          }
      }
  }

fn cut_after_fill (encoding : Encoding) (value : Int) (last : Int) : Moved Bool =
  match encoding {
    MkEncoding _ _ _ _ filling ↦
      match filling {
        Unfilled _ ↦ nothing_valid;
        Filled gives_octets ↦
          match gives_octets {
            True ↦ decided encoding value last (Wrong True);
            False ↦ nothing_valid
          }
      }
  }
```

The digit of a symbol comes from a table of 256 octets, made once: the octet at
`n` is the digit of the symbol with code `n`, or 255 if there is none.

```ken
fn value_in (table : Bytes) (octet : UInt8) : Option Int =
  match bytes_at table (uint8_to_int octet) {
    -- The table has an entry for every octet.
    None ↦ None Int;
    Some entry ↦
      match entry {
        255 ↦ None Int;
        _ ↦ Some Int (uint8_to_int entry)
      }
  }

fn values (symbols : Bytes) (spelling : Bytes) : Bytes =
  with_digits (with_digits no_digits 0 (bytes_to_list spelling)) 0 (bytes_to_list symbols)

const no_digits : Bytes =
  let sixteen : Bytes =
    b"\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff"
  in
    twice (twice (twice (twice sixteen)))

fn twice (text : Bytes) : Bytes = bytes_concat text text

fn with_digits (table : Bytes) (digit : Int) (symbols : List UInt8) : Bytes =
  match symbols {
    Nil ↦ table;
    Cons symbol more ↦
      with_digits
        (with_octet table (uint8_to_int symbol) (int_to_uint8_raw digit))
        (add_int digit 1)
        more
  }

-- `table` with `octet` at `place`, which is less than 256.
fn with_octet (table : Bytes) (place : Int) (octet : UInt8) : Bytes =
  match bytes_slice table 0 place {
    None ↦ table;
    Some before ↦
      match bytes_slice table (add_int place 1) (sub_int 255 place) {
        None ↦ table;
        Some later ↦ around before (list_to_bytes (Cons UInt8 octet (Nil UInt8))) later
      }
  }
```

## Reading and writing

`feedOperand` of `Capability.System.Operand` opens FILE, or takes standard input
for `-`, reads it in pieces of at most 4096 octets, and closes it. Each piece is
converted and written before the next one is read, so the tool holds no more than a
piece of the input and its text, and for z85 the text that waits. An endless input
gives output from the start.

The run stops when it has read the group with the first bad symbol. When a write
fails, the run goes on until the output comes to more than 4096 octets, as in GNU.
So on a full device a short invalid text is reported as invalid as well.

```ken
-- The state of the converter, and what has failed so far.
data Passage s = MkPassage s Report

-- Why the run stops before the input ends: a bad symbol, or standard output.
data Stopped s = AtBadSymbol (Passage s) | OutputEnds Report

proc convert
      (s : Type) (converter : Converter s) (cap : Cap ReadOnly) (name : Bytes)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match converter {
    MkConverter first _ _ last ↦
      host_bind
        ReadOnly
        (OperandAnswer (Fed (Passage s) (Stopped s)))
        ExitCode
        (feedOperand
          ReadOnly
          (Passage s)
          (Stopped s)
          cap
          name
          (convert_piece s converter)
          (MkPassage s first no_report))
        (λanswer. finish_with_rest (rest_of s last name answer))
  }

proc convert_piece
      (s : Type) (converter : Converter s) (passage : Passage s) (piece : Bytes)
    : HostIO ReadOnly (Turn (Passage s) (Stopped s))
    visits [Console] =
  match converter {
    MkConverter _ step is_over _ ↦
      match passage {
        MkPassage state report ↦
          match run s step state (bytes_to_list piece) {
            MkMoved next written ↦
              host_bind
                ReadOnly
                Sent
                (Turn (Passage s) (Stopped s))
                (put (list_to_bytes written) report)
                (λsent.
                  host_pure
                    ReadOnly
                    (Turn (Passage s) (Stopped s))
                    (after_piece s (is_over next) next sent))
          }
      }
  }

fn after_piece
      (s : Type) (over : Bool) (next : s) (sent : Sent)
    : Turn (Passage s) (Stopped s) =
  match sent {
    RunEnds ended ↦ Done (Passage s) (Stopped s) (OutputEnds s ended);
    StillOpen report ↦
      match over {
        True ↦ Done (Passage s) (Stopped s) (AtBadSymbol s (MkPassage s next report));
        False ↦ Again (Passage s) (Stopped s) (MkPassage s next report)
      }
  }

proc put (output : Bytes) (report : Report) : HostIO ReadOnly Sent visits [Console] =
  put_piece ReadOnly b"basenc" lost_output_ends output report

const lost_output_ends : PieceRule = MkPieceRule 4097 b"write error"
```

`rest_of` says what is still to be written when the input is closed, and which
problem is told after it. `finish_with_rest` does both. A failed close is told only
if nothing else was wrong.

```ken
data Rest = MkRest Bytes (Option Bytes) Report

fn rest_of
      (s : Type)
      (last : s → Last)
      (name : Bytes)
      (answer : OperandAnswer (Fed (Passage s) (Stopped s)))
    : Rest =
  match answer {
    OperandUnopened why ↦ MkRest b"" (Some Bytes (about name why)) no_report;
    OperandRead fed ↦ after_reading s last fed (None Bytes);
    OperandUnclosed fed why ↦ after_reading s last fed (Some Bytes (about name why))
  }

fn after_reading
      (s : Type) (last : s → Last) (fed : Fed (Passage s) (Stopped s)) (unclosed : Option Bytes)
    : Rest =
  match fed {
    FedToEnd passage ↦ last_rest s last passage unclosed;
    FedToFailure passage why ↦
      match passage {
        MkPassage _ report ↦ MkRest b"" (Some Bytes (unreadable why)) report
      };
    FedUntil stopped ↦
      match stopped {
        AtBadSymbol passage ↦ last_rest s last passage unclosed;
        OutputEnds report ↦ MkRest b"" (None Bytes) report
      }
  }

fn last_rest
      (s : Type) (last : s → Last) (passage : Passage s) (unclosed : Option Bytes)
    : Rest =
  match passage {
    MkPassage state report ↦
      match last state {
        MkLast octets problem ↦
          match problem {
            None ↦ MkRest (list_to_bytes octets) unclosed report;
            Some _ ↦ MkRest (list_to_bytes octets) problem report
          }
      }
  }

proc finish_with_rest (rest : Rest) : HostIO ReadOnly ExitCode visits [Console] =
  match rest {
    MkRest output problem report ↦
      host_bind
        ReadOnly
        Sent
        ExitCode
        (put output report)
        (λsent.
          match sent {
            RunEnds ended ↦ finish ReadOnly b"basenc" ended;
            StillOpen later ↦
              match problem {
                None ↦ finish ReadOnly b"basenc" later;
                Some text ↦
                  host_bind
                    ReadOnly
                    Report
                    ExitCode
                    (complain ReadOnly b"basenc" text later)
                    (finish ReadOnly b"basenc")
              }
          })
  }
```

## Options

Options may come before or after the operand, and letters may share an argument,
as in `-dw5`. After `--` every argument is an operand, and a lone `-` is one
anywhere. If `POSIXLY_CORRECT` is set, the first operand ends the options too. The
arguments are read in order, and the first `--help`, `--version` or refused option
ends the run. That there is an encoding, and no second operand, is looked at after
all options.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`, which stand in the order in which GNU lists the names if a start fits
several. A full name always means itself, so `--base64` is clear although
`--base64url` starts with it.

```ken
-- The tool's own name for each option.
data Meaning = Decodes | Wraps | Ignores | Chooses Encoding | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name Meaning 'd' Proved b"--decode" Valueless b"decode" Decodes)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'w'
      Proved
      b"--wrap"
      (ValueMustFollow b"COLS")
      b"lines of COLS symbols, not 76; 0 for one line"
      Wraps)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'i'
      Proved
      b"--ignore-garbage"
      Valueless
      b"skip what is no symbol when decoding"
      Ignores)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--base64" Valueless b"the alphabet of base64" (Chooses base64))
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--base64url"
      Valueless
      b"the same with - and _ for + and /"
      (Chooses base64url))
  (Cons
    (Described Meaning)
    (only_name Meaning b"--base32" Valueless b"the alphabet of base32" (Chooses base32))
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--base32hex"
      Valueless
      b"digits and the letters A to V"
      (Chooses base32hex))
  (Cons
    (Described Meaning)
    (only_name Meaning b"--base16" Valueless b"hexadecimal digits" (Chooses base16))
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--base2msbf"
      Valueless
      b"0 and 1, the highest bit first"
      (Chooses base2msbf))
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--base2lsbf"
      Valueless
      b"0 and 1, the lowest bit first"
      (Chooses base2lsbf))
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--z85"
      Valueless
      b"85 characters, for groups of 4 octets"
      (Chooses z85))
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning))))))))))))))

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: basenc --ENCODING [OPTION]... [FILE]\n"
    (Cons Bytes b"Encode FILE in the named encoding, or decode it.\n"
    (Cons Bytes b"With no FILE, or if FILE is -, read standard input.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes))))))

-- The encoding, whether -d and -i were given, COLS, and the operands, the last one first.
data Settings = MkSettings (Option Encoding) Bool Bool Int (List Bytes)

const no_settings : Settings = MkSettings (None Encoding) False False 76 (Nil Bytes)

data Job = MkJob Encoding Bool Bool Int Bytes

fn read_command_line (posix : Bool) (argv : List Bytes) : Result Ending Job =
  match read_described
  Meaning
  Settings b"basenc" options
  posix
  after_argument
  no_settings
  argv {
    Err ending ↦ Err Ending Job ending;
    Ok settings ↦
      match settings {
        MkSettings chosen decodes ignores columns operands ↦
          match chosen {
            None ↦ Err Ending Job (misuse b"basenc" b"missing encoding type");
            Some encoding ↦
              with_operand (MkJob encoding decodes ignores columns) (reverse Bytes operands)
          }
      }
  }

fn with_operand (job : Bytes → Job) (operands : List Bytes) : Result Ending Job =
  match operands {
    Nil ↦ Ok Ending Job (job b"-");
    Cons operand more ↦
      match more {
        Nil ↦ Ok Ending Job (job operand);
        Cons extra _ ↦
          Err
            Ending
            Job
            (misuse b"basenc" (bytes_concat b"extra operand " (quote_operand_bytes extra)))
      }
  }

fn after_argument (seen : Settings) (chosen : Chosen Meaning) : Result Ending Settings =
  match seen {
    MkSettings encoding decodes ignores columns operands ↦
      match chosen {
        ChosenOperand operand ↦
          Ok
            Ending
            Settings
            (MkSettings encoding decodes ignores columns (Cons Bytes operand operands));
        ChosenOption meaning value ↦
          match meaning {
            Decodes ↦ Ok Ending Settings (MkSettings encoding True ignores columns operands);
            Ignores ↦ Ok Ending Settings (MkSettings encoding decodes True columns operands);
            Chooses other ↦
              Ok
                Ending
                Settings
                (MkSettings (Some Encoding other) decodes ignores columns operands);
            Wraps ↦ with_columns value seen;
            PrintsHelp ↦ Err Ending Settings (OwnText help_text);
            PrintsVersion ↦ Err Ending Settings (OwnText b"basenc (Ken examples)\n")
          }
      }
  }
```

COLS is blanks, a sign and decimal digits, in this order, and nothing after them.
Only the digits are needed. That is what `signed_count` of `Data.Text.CountText`
reads. A negative number is refused, `-0` is 0, and a number above 2^63 - 1 counts
as 0.

```ken
-- `-w` comes always with a value, by its rule.
fn with_columns (value : Option Bytes) (seen : Settings) : Result Ending Settings =
  match value {
    None ↦ Ok Ending Settings seen;
    Some text ↦
      match columns_in text {
        None ↦
          Err
            Ending
            Settings
            (Refusal (bytes_concat b"invalid wrap size: " (quote_operand_bytes text)));
        Some columns ↦
          match seen {
            MkSettings encoding decodes ignores _ operands ↦
              Ok Ending Settings (MkSettings encoding decodes ignores columns operands)
          }
      }
  }

fn columns_in (text : Bytes) : Option Int =
  match signed_count text {
    None ↦ None Int;
    Some read ↦
      match read {
        MkSigned _ number ↦
          match leq_int 0 number {
            False ↦ None Int;
            True ↦
              match leq_int number longest_line {
                True ↦ Some Int number;
                False ↦ Some Int 0
              }
          }
      }
  }

const longest_line : Int = 9223372036854775807
```

## Messages

A problem with the input is told first, and then what was lost of the output:
`Capability.Process.Report` keeps the record, and leaves out the reason of a failed
write if another message came after it. The name of a file is quoted as a shell
word, and a COLS or an extra operand as GNU quotes an operand.

```ken
fn about (name : Bytes) (why : ResourceError) : Bytes =
  around (shell_escape_bytes name) b": " (resource_error_text why)

fn unreadable (why : ResourceError) : Bytes =
  bytes_concat b"read error: " (resource_error_text why)
```

## Exit codes

| Code | When |
|---|---|
| 0 | all of the input was converted and written |
| 1 | the arguments were refused, the input could not be read or was invalid, or output was lost |

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row, but for the
last:

- **`--help` and `--version`** print this tool's own text.
- **`W`, `X`, `Y` and `Z` in base32hex** are invalid. GNU reads them as the digits
  22 to 25 unless `-i` is given, although the alphabet ends at `V`, and exits 0.
- **A `+` or `/` in base64url** does not take back the octets before it. GNU looks
  for the two in each 5600 octets of the text before it decodes them, so `TWFu+`
  gives nothing there and `Man` here. Both say `invalid input`.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.
- **Closed standard streams.** A closed standard input reads as empty, a closed
  standard output takes every write, and the exit is 0. GNU prints
  `Bad file descriptor` for either and exits 1.
- **An input that does not end.** After almost 2^55 reads the tool prints `basenc:
  read error: File too large` and exits 1. Under `ken run` a piece of a single octet
  took 0.1 s of processor time, so that is over 50 million years away. It has no
  row.

## Authoring findings

- **The way back is tested, not proved.** Ken has no laws for the product and the
  quotient of `Int`, so nothing here proves that a decoded group is the one that
  was encoded. The test does it with every octet in every place of a group.
  `Protocol.Encoding.Base64` and `Protocol.Encoding.Base32` have that proof. They
  split an octet into bits, and they need the whole text at once.
- **The tool builds natively, and its memory is limited.** `ken native-build` took
  about two minutes on a busy machine. The resource profile that it is given fixes
  the memory of the program, and the program gives most of it back from one chunk
  of the input to the next. With 65,536 nodes in each region it wrote and read
  back 262,144 octets in base64, base64url, base32 and base32hex, and read that many
  back from every other form. It writes up to 4,057 octets in base16, 1,406 in each
  form of base2 and 16,112 in z85. With four more it prints `ken native trap:
  capacity exhausted: invocation nodes: limit 65536, requested 65537` and ends by
  SIGABRT. Up to there its output equals GNU's. The rows of this tool's test run it
  under `ken run` only, which has no such limit.
- **The step of the loop gets the whole converter,** and takes the codec's function
  out of it in each turn. If `convert` hands it the function alone, `ken
  native-build` refuses the program, since it does not see which function that is.
- **Time.** With the debug build of `ken`, checking the program took about 12 s of
  processor time, and then each octet of the input 1 to 2 ms, and 4 ms for the
  eight symbols of base2.
