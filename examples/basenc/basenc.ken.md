# `basenc`: encode or decode in base64, base32, base16, base2 and z85

`basenc --ENCODING [-d] [-i] [-w COLS] [--] [FILE]` writes FILE as text in the
named encoding, or with `-d` reads such a text and writes the octets behind it, as
GNU `basenc` 9.7 does with `LC_ALL=C`. Without FILE, or for `-`, it reads standard
input. FILE is any path:

```sh
ken run examples/basenc/basenc.ken.md -- --ENCODING [-d] [-i] [-w COLS] [--] [FILE]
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

- **`-w COLS`** breaks the text into lines of COLS symbols, 76 if it is not given.
  `-w 0` writes one line without a newline.
- **`-d`** decodes. Newlines in the text are skipped.
- **`-i`** skips everything else that is not a symbol, too, except `=`. In z85,
  where `=` is a symbol, it does not skip NUL.

A long option may be shortened, as in `--base64u`, and the last encoding named
counts.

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
every symbolic link.

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer (BufferHandle)

import Capability.System.ErrorText
  (LostOutput,
    LostWithReason,
    LostWithoutReason,
    NoneLost,
    after_message,
    after_write,
    errno_text,
    io_error_errno,
    io_error_text,
    resource_io_error,
    write_error_text)

import Capability.System.IO
  (Again,
    Done,
    InputChunk,
    InputEnd,
    InputFailed,
    InputOctets,
    Turn,
    loop_doublings,
    readNextChunk,
    readStdinChunk,
    repeat_turns)

import Capability.System.Resource
  (ResourceBracketResult,
    ResourceEnd,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resource_as_error,
    resource_bracket_end,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses (bool_and, bytes_deceq_eq)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (filter, list_append, map, reverse)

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
          match settled (read_options (has_name b"POSIXLY_CORRECT" env) no_settings argv) {
            Err problem ↦ report (MkEnded NoneLost (Some Bytes problem));
            Ok job ↦
              match job {
                MkJob encoding decodes ignores columns file ↦
                  match decodes {
                    False ↦ with_input cap file (convert Writing (encoder encoding columns));
                    True ↦ with_input cap file (convert Reading (decoder encoding ignores))
                  }
              }
          }
      }
  }

fn has_name (name : Bytes) (env : List (Prod Bytes Bytes)) : Bool =
  match env {
    Nil ↦ False;
    Cons entry rest ↦
      match entry {
        MkProd key _ ↦
          match bytes_deceq_eq key name {
            True ↦ True;
            False ↦ has_name name rest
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

`repeat_turns` from `Capability.System.IO` is the loop. In each turn a chunk is
read, converted and written, so the tool holds no more than a chunk of the input
and its text, and for z85 the text that waits. An endless input gives output from
the start. `foldFile` and `foldStdin` would hold all of the output until the input
ended.

The run stops when it has read the group with the first bad symbol. When a write
fails, nothing more is written, but the run goes on until the output comes to more
than 4096 octets, as in GNU. So on a full device a short invalid text is reported
as invalid as well.

The loop makes at most 2^54 turns. Past that the run would end with
`basenc: read error: File too large` and exit 1. No real run gets there: under
`ken run` a turn with a single octet took 0.1 s of processor time, so the bound is
over 50 million years away.

```ken
-- What was lost, and what was wrong with the input.
data Ended = MkEnded LostOutput (Option Bytes)

const most_after_a_loss : Int = 4096

-- The octets of output, what was lost of them, and the state.
data Passage s = MkPassage Int LostOutput s

proc convert
      (s : Type) (converter : Converter s) (source : HostIO ReadOnly InputChunk)
    : HostIO ReadOnly Ended
    visits [FS, Console] =
  match converter {
    MkConverter first step is_over last ↦
      host_bind
        ReadOnly
        (Turn (Passage s) Ended)
        Ended
        (repeat_turns
          ReadOnly
          (Passage s)
          Ended
          (convert_chunk s converter source)
          loop_doublings
          (MkPassage s 0 NoneLost first))
        (λturn.
          host_pure
            ReadOnly
            Ended
            (match turn {
              Done ended ↦ ended;
              Again passage ↦
                match passage {
                  MkPassage _ lost _ ↦ unreadable lost (errno_text 27)
                }
            }))
  }

proc convert_chunk
      (s : Type)
      (converter : Converter s)
      (source : HostIO ReadOnly InputChunk)
      (passage : Passage s)
    : HostIO ReadOnly (Turn (Passage s) Ended)
    visits [FS, Console] =
  match converter {
    MkConverter _ step is_over last ↦
      match passage {
        MkPassage produced lost state ↦
          host_bind
            ReadOnly
            InputChunk
            (Turn (Passage s) Ended)
            source
            (λchunk.
              match chunk {
                InputFailed failure ↦
                  host_pure
                    ReadOnly
                    (Turn (Passage s) Ended)
                    (Done (Passage s) Ended (unreadable lost (resource_reason failure)));
                InputEnd ↦ finish s lost (last state);
                InputOctets octets ↦
                  match run s step state (bytes_to_list octets) {
                    MkMoved next written ↦
                      let output : Bytes =
                        list_to_bytes written
                      in
                        host_bind
                          ReadOnly
                          LostOutput
                          (Turn (Passage s) Ended)
                          (put lost output)
                          (λlost_now.
                            match is_over next {
                              True ↦ finish s lost_now (last next);
                              False ↦
                                host_pure
                                  ReadOnly
                                  (Turn (Passage s) Ended)
                                  (next_turn
                                    s
                                    (MkPassage
                                      s
                                      (add_int produced (bytes_length output))
                                      lost_now
                                      next))
                            })
                  }
              })
      }
  }

fn next_turn (s : Type) (passage : Passage s) : Turn (Passage s) Ended =
  match passage {
    MkPassage produced lost _ ↦
      match lost {
        NoneLost ↦ Again (Passage s) Ended passage;
        LostWithReason _ ↦ after_a_loss s produced passage lost;
        LostWithoutReason ↦ after_a_loss s produced passage lost
      }
  }

fn after_a_loss
      (s : Type) (produced : Int) (passage : Passage s) (lost : LostOutput)
    : Turn (Passage s) Ended =
  match leq_int produced most_after_a_loss {
    True ↦ Again (Passage s) Ended passage;
    False ↦ Done (Passage s) Ended (MkEnded lost (None Bytes))
  }

proc finish
      (s : Type) (lost : LostOutput) (last : Last)
    : HostIO ReadOnly (Turn (Passage s) Ended)
    visits [Console] =
  match last {
    MkLast octets problem ↦
      host_bind
        ReadOnly
        LostOutput
        (Turn (Passage s) Ended)
        (put lost (list_to_bytes octets))
        (λlost_now.
          host_pure
            ReadOnly
            (Turn (Passage s) Ended)
            (Done (Passage s) Ended (MkEnded lost_now problem)))
  }

-- Nothing is written after a loss, so that the output never has a gap.
proc put (lost : LostOutput) (output : Bytes) : HostIO ReadOnly LostOutput visits [Console] =
  match lost {
    NoneLost ↦
      match output {
        b"" ↦ host_pure ReadOnly LostOutput lost;
        _ ↦
          host_bind
            ReadOnly
            (Result IOError Unit)
            LostOutput
            (host_console ReadOnly (Result IOError Unit) (write ConsoleStream.Stdout output))
            (λwritten. host_pure ReadOnly LostOutput (after_write written lost))
      };
    LostWithReason _ ↦ host_pure ReadOnly LostOutput lost;
    LostWithoutReason ↦ host_pure ReadOnly LostOutput lost
  }

fn unreadable (lost : LostOutput) (reason : Bytes) : Ended =
  MkEnded lost (Some Bytes (bytes_concat b"read error: " reason))
```

`with_input` opens FILE and hands the body the action that reads its next chunk.
The file is closed before anything is said about the run. The host refuses to
open a directory, and GNU opens it and then fails to read, so the message is the
one for reading.

```ken
proc with_input
      (cap : Cap ReadOnly)
      (file : Option Bytes)
      (body : HostIO ReadOnly InputChunk → HostIO ReadOnly Ended)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match file {
    None ↦ from_stdin body;
    Some name ↦
      match name {
        b"-" ↦ from_stdin body;
        b"" ↦ report (unopened name IOError.NotFound);
        _ ↦
          host_bind
            ReadOnly
            (Result ResourceError (ResourceBracketResult Ended Ended))
            ExitCode
            (withBuffer
              ReadOnly
              Ended
              Ended
              buffer_length
              (λbuffer. resource_as_error ReadOnly Ended (from_file cap name buffer body)))
            (λdone.
              match done {
                Err failure ↦ report (unreadable NoneLost (resource_reason failure));
                Ok bracket ↦ report (closed name (resource_bracket_end Ended bracket))
              })
      }
  }

const buffer_length : Int = 4096

proc from_stdin
      (body : HostIO ReadOnly InputChunk → HostIO ReadOnly Ended)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  host_bind ReadOnly Ended ExitCode (body (readStdinChunk ReadOnly)) report

proc from_file
      (cap : Cap ReadOnly)
      (name : Bytes)
      (buffer : BufferHandle)
      (body : HostIO ReadOnly InputChunk → HostIO ReadOnly Ended)
    : HostIO ReadOnly Ended
    visits [FS, Console] =
  host_bind
    ReadOnly
    (Result FileError (ResourceBracketResult Ended Ended))
    Ended
    (withResource
      ReadOnly
      Ended
      Ended
      cap
      name
      ResourceOpenMode.ResourceRead
      (λopened. resource_as_error ReadOnly Ended (body (readNextChunk ReadOnly opened buffer))))
    (λdone.
      host_pure
        ReadOnly
        Ended
        (match done {
          Err failure ↦
            match failure {
              MkFileError _ _ cause ↦ unopened name cause
            };
          Ok bracket ↦ closed name (resource_bracket_end Ended bracket)
        }))

fn unopened (name : Bytes) (cause : IOError) : Ended =
  match is_directory cause {
    True ↦ unreadable NoneLost (io_error_text cause);
    False ↦ MkEnded NoneLost (Some Bytes (about name (io_error_text cause)))
  }

fn is_directory (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦ eq_int errno 21
  }

-- A run that already has a problem keeps it.
fn closed (name : Bytes) (end : ResourceEnd Ended) : Ended =
  match end {
    ResourceReleased ended ↦ ended;
    ResourceNoValue failure ↦
      MkEnded NoneLost (Some Bytes (about name (resource_reason failure)));
    ResourceUnreleased ended failure ↦
      match ended {
        MkEnded lost problem ↦
          match problem {
            Some _ ↦ ended;
            None ↦ MkEnded lost (Some Bytes (about name (resource_reason failure)))
          }
      }
  }
```

## Options

GNU reads options anywhere among the operands, until `--`. If the environment has
`POSIXLY_CORRECT`, even empty, the first operand ends the options too. Letters may
share an argument, as in `-dw5`. The arguments are read in order, and the first
one that is refused ends the run.

```ken
data Settings = MkSettings (Option Encoding) Bool Bool Int (List Bytes)

-- No encoding, no -d, no -i, 76 columns, and no operands. The operands stand
-- with the last one first.
const no_settings : Settings = MkSettings (None Encoding) False False 76 (Nil Bytes)

data Job = MkJob Encoding Bool Bool Int (Option Bytes)

fn settled (chosen : Result Bytes Settings) : Result Bytes Job =
  match chosen {
    Err problem ↦ Err Bytes Job problem;
    Ok settings ↦
      match settings {
        MkSettings chosen_encoding decodes ignores columns operands ↦
          match chosen_encoding {
            None ↦ Err Bytes Job (misuse b"missing encoding type");
            Some encoding ↦
              match reverse Bytes operands {
                Nil ↦ Ok Bytes Job (MkJob encoding decodes ignores columns (None Bytes));
                Cons file more ↦
                  match more {
                    Nil ↦
                      Ok Bytes Job (MkJob encoding decodes ignores columns (Some Bytes file));
                    Cons extra _ ↦
                      Err
                        Bytes
                        Job
                        (misuse (bytes_concat b"extra operand " (quote_operand_bytes extra)))
                  }
              }
          }
      }
  }

-- What an option leaves: settings to go on with; the settings before `-w` or
-- `--wrap`, which still needs its value, and the message for a missing one; or the
-- message that ends the run.
data Step = Continue Settings | WantsColumns Settings Bytes | Stop Bytes

fn read_options (posix : Bool) (seen : Settings) (argv : List Bytes) : Result Bytes Settings =
  match argv {
    Nil ↦ Ok Bytes Settings seen;
    Cons first rest ↦
      match argument_kind first {
        Operand ↦
          match posix {
            True ↦ Ok Bytes Settings (with_operands seen argv);
            False ↦ read_options posix (with_operand seen first) rest
          };
        EndOfOptions ↦ Ok Bytes Settings (with_operands seen rest);
        LongOption text ↦ stepped posix (long_option seen text) rest;
        Letters letters ↦ stepped posix (read_letters seen letters) rest
      }
  }

fn stepped (posix : Bool) (step : Step) (rest : List Bytes) : Result Bytes Settings =
  match step {
    Stop problem ↦ Err Bytes Settings problem;
    Continue settings ↦ read_options posix settings rest;
    WantsColumns settings missing ↦
      match rest {
        Nil ↦ Err Bytes Settings missing;
        Cons value more ↦
          match with_columns settings value {
            Err problem ↦ Err Bytes Settings problem;
            Ok changed ↦ read_options posix changed more
          }
      }
  }

data Argument = Operand | EndOfOptions | LongOption (List UInt8) | Letters (List UInt8)

-- The text of a long option is what follows its two dashes.
fn argument_kind (argument : Bytes) : Argument =
  match bytes_to_list argument {
    Nil ↦ Operand;
    Cons first rest ↦
      match first {
        45 ↦
          match rest {
            Nil ↦ Operand;
            Cons second name ↦
              match second {
                45 ↦
                  match name {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ LongOption name
                  };
                _ ↦ Letters rest
              }
          };
        _ ↦ Operand
      }
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings encoding decodes ignores columns operands ↦
      MkSettings encoding decodes ignores columns (Cons Bytes operand operands)
  }

fn with_operands (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
  }

fn read_letters (seen : Settings) (letters : List UInt8) : Step =
  match letters {
    Nil ↦ Continue seen;
    Cons letter more ↦
      match letter {
        100 ↦ read_letters (with_decoding seen) more;
        105 ↦ read_letters (with_ignoring seen) more;
        119 ↦
          match more {
            Nil ↦ WantsColumns seen (misuse b"option requires an argument -- 'w'");
            Cons _ _ ↦ columns_step seen (list_to_bytes more)
          };
        _ ↦
          Stop
            (misuse
              (around
                b"invalid option -- '"
                (list_to_bytes (Cons UInt8 letter (Nil UInt8)))
                b"'"))
      }
  }

fn with_decoding (seen : Settings) : Settings =
  match seen {
    MkSettings encoding _ ignores columns operands ↦
      MkSettings encoding True ignores columns operands
  }

fn with_ignoring (seen : Settings) : Settings =
  match seen {
    MkSettings encoding decodes _ columns operands ↦
      MkSettings encoding decodes True columns operands
  }

fn with_encoding (seen : Settings) (encoding : Encoding) : Settings =
  match seen {
    MkSettings _ decodes ignores columns operands ↦
      MkSettings (Some Encoding encoding) decodes ignores columns operands
  }

fn columns_step (seen : Settings) (value : Bytes) : Step =
  match with_columns seen value {
    Err problem ↦ Stop problem;
    Ok settings ↦ Continue settings
  }

fn with_columns (seen : Settings) (value : Bytes) : Result Bytes Settings =
  match read_columns value {
    None ↦ Err Bytes Settings (bytes_concat b"invalid wrap size: " (quote_operand_bytes value));
    Some columns ↦
      match seen {
        MkSettings encoding decodes ignores _ operands ↦
          Ok Bytes Settings (MkSettings encoding decodes ignores columns operands)
      }
  }
```

**COLS** has blanks, a sign and decimal digits, in this order, and nothing after
them. Only the digits are needed. A negative number is refused, and one above 2^63
- 1 counts as 0.

```ken
const longest_line : Int = 9223372036854775807

fn read_columns (value : Bytes) : Option Int =
  match without_blanks (bytes_to_list value) {
    Nil ↦ None Int;
    Cons first rest ↦
      match first {
        43 ↦ at_most_longest (whole_number rest);
        45 ↦
          match whole_number rest {
            None ↦ None Int;
            Some number ↦
              match eq_int number 0 {
                True ↦ Some Int 0;
                False ↦ None Int
              }
          };
        _ ↦ at_most_longest (whole_number (Cons UInt8 first rest))
      }
  }

fn at_most_longest (number : Option Int) : Option Int =
  match number {
    None ↦ None Int;
    Some columns ↦
      match leq_int columns longest_line {
        True ↦ number;
        False ↦ Some Int 0
      }
  }

fn whole_number (digits : List UInt8) : Option Int =
  match digits {
    Nil ↦ None Int;
    Cons _ _ ↦ number_from 0 digits
  }

fn number_from (number : Int) (digits : List UInt8) : Option Int =
  match digits {
    Nil ↦ Some Int number;
    Cons first rest ↦
      let digit : Int =
        sub_int (uint8_to_int first) 48
      in
        match bool_and (leq_int 0 digit) (leq_int digit 9) {
          False ↦ None Int;
          True ↦ number_from (add_int (mul_int number 10) digit) rest
        }
  }

fn without_blanks (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons first rest ↦
      match is_blank first {
        True ↦ without_blanks rest;
        False ↦ octets
      }
  }

-- A space, or one of the octets from HT to CR.
fn is_blank (octet : UInt8) : Bool =
  match octet {
    32 ↦ True;
    9 ↦ True;
    10 ↦ True;
    11 ↦ True;
    12 ↦ True;
    13 ↦ True;
    _ ↦ False
  }
```

**Long options** may be shortened to any start that fits only one name. A full
name always means itself, so `--base64` is clear although `--base64url` starts
with it. If several fit, the message lists them in the order of this table, which
is GNU's. `--help` and `--version` are in it so that the list is the same, but
they are refused.

```ken
data Action = Choose Encoding | Decode | Ignore | Columns | Refuse

data LongName = MkLongName Bytes Action

const long_names : List LongName =
  Cons LongName (MkLongName b"decode" Decode)
  (Cons LongName (MkLongName b"wrap" Columns)
  (Cons LongName (MkLongName b"ignore-garbage" Ignore)
  (Cons LongName (MkLongName b"base64" (Choose base64))
  (Cons LongName (MkLongName b"base64url" (Choose base64url))
  (Cons LongName (MkLongName b"base32" (Choose base32))
  (Cons LongName (MkLongName b"base32hex" (Choose base32hex))
  (Cons LongName (MkLongName b"base16" (Choose base16))
  (Cons LongName (MkLongName b"base2msbf" (Choose base2msbf))
  (Cons LongName (MkLongName b"base2lsbf" (Choose base2lsbf))
  (Cons LongName (MkLongName b"z85" (Choose z85))
  (Cons LongName (MkLongName b"help" Refuse)
  (Cons LongName (MkLongName b"version" Refuse)
  (Nil LongName)))))))))))))

fn long_option (seen : Settings) (text : List UInt8) : Step =
  match cut_at_equals text {
    MkCut name value ↦
      match filter LongName (is_named name) long_names {
        Cons exact _ ↦ chosen seen text exact value;
        Nil ↦
          match filter LongName (starts_with name) long_names {
            Nil ↦ Stop (unrecognized text);
            Cons only more ↦
              match more {
                Nil ↦ chosen seen text only value;
                Cons _ _ ↦
                  Stop
                    (misuse
                      (around
                        b"option '--"
                        (list_to_bytes text)
                        (bytes_concat
                          b"' is ambiguous; possibilities:"
                          (possibilities (Cons LongName only more)))))
              }
          }
      }
  }

fn unrecognized (text : List UInt8) : Bytes =
  misuse (around b"unrecognized option '--" (list_to_bytes text) b"'")

fn possibilities (names : List LongName) : Bytes =
  match names {
    Nil ↦ b"";
    Cons first more ↦
      match first {
        MkLongName name _ ↦ bytes_concat (around b" '--" name b"'") (possibilities more)
      }
  }

fn chosen
      (seen : Settings) (text : List UInt8) (found : LongName) (value : Option Bytes)
    : Step =
  match found {
    MkLongName name action ↦
      match action {
        Refuse ↦ Stop (unrecognized text);
        Columns ↦
          match value {
            Some given ↦ columns_step seen given;
            None ↦ WantsColumns seen (misuse b"option '--wrap' requires an argument")
          };
        Decode ↦ without_value name value (with_decoding seen);
        Ignore ↦ without_value name value (with_ignoring seen);
        Choose encoding ↦ without_value name value (with_encoding seen encoding)
      }
  }

fn without_value (name : Bytes) (value : Option Bytes) (settings : Settings) : Step =
  match value {
    None ↦ Continue settings;
    Some _ ↦ Stop (misuse (around b"option '--" name b"' doesn't allow an argument"))
  }

-- The text before the first `=`, and the text after it if there is one.
data Cut = MkCut (List UInt8) (Option Bytes)

fn cut_at_equals (text : List UInt8) : Cut =
  match text {
    Nil ↦ MkCut (Nil UInt8) (None Bytes);
    Cons first rest ↦
      match first {
        61 ↦ MkCut (Nil UInt8) (Some Bytes (list_to_bytes rest));
        _ ↦
          match cut_at_equals rest {
            MkCut name value ↦ MkCut (Cons UInt8 first name) value
          }
      }
  }

fn is_named (name : List UInt8) (entry : LongName) : Bool =
  match entry {
    MkLongName known _ ↦ bytes_deceq_eq known (list_to_bytes name)
  }

fn starts_with (name : List UInt8) (entry : LongName) : Bool =
  match entry {
    MkLongName known _ ↦ is_start name (bytes_to_list known)
  }

fn is_start (start : List UInt8) (text : List UInt8) : Bool =
  match start {
    Nil ↦ True;
    Cons first more ↦
      match text {
        Nil ↦ False;
        Cons other rest ↦
          bool_and (eq_int (uint8_to_int first) (uint8_to_int other)) (is_start more rest)
      }
  }
```

## Messages

A problem with the input is told first, and then what was lost of the output, with
the record in `Capability.System.ErrorText`: the reason of a failed write is left
out if another message came after it. The name of a file is quoted as a shell
word, and a COLS or an extra operand as GNU quotes an operand.

```ken
proc report (ended : Ended) : HostIO ReadOnly ExitCode visits [Console] =
  match ended {
    MkEnded lost problem ↦
      match problem {
        None ↦ report_loss lost ExitCode.Success;
        Some message ↦
          host_bind
            ReadOnly
            Unit
            ExitCode
            (complain message)
            (λ_. report_loss (after_message lost) (ExitCode.Failure 1))
      }
  }

proc report_loss
      (lost : LostOutput) (code : ExitCode)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  match write_error_text lost {
    None ↦ host_pure ReadOnly ExitCode code;
    Some message ↦
      host_bind
        ReadOnly
        Unit
        ExitCode
        (complain message)
        (λ_. host_pure ReadOnly ExitCode (ExitCode.Failure 1))
  }

-- The exit code does not depend on whether the message could be written.
proc complain (message : Bytes) : HostIO ReadOnly Unit visits [Console] =
  host_bind
    ReadOnly
    (Result IOError Unit)
    Unit
    (host_console
      ReadOnly
      (Result IOError Unit)
      (write ConsoleStream.Stderr (around b"basenc: " message b"\n")))
    (λ_. host_pure ReadOnly Unit MkUnit)

fn misuse (problem : Bytes) : Bytes =
  bytes_concat problem b"\nTry 'basenc --help' for more information."

fn about (name : Bytes) (reason : Bytes) : Bytes = around (shell_escape_bytes name) b": " reason

-- A host error has the C library's text. Every other resource failure is the
-- tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }

fn around (before : Bytes) (text : Bytes) (later : Bytes) : Bytes =
  bytes_concat before (bytes_concat text later)
```

## Exit codes

| Code | When |
|---|---|
| 0 | all of the input was converted and written |
| 1 | the arguments were refused, the input could not be read or was invalid, or output was lost |

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **`--help` and `--version`** are refused as unknown options are.
- **`W`, `X`, `Y` and `Z` in base32hex** are invalid. GNU reads them as the digits
  22 to 25 unless `-i` is given, although the alphabet ends at `V`, and exits 0.
- **A `+` or `/` in base64url** does not take back the octets before it. GNU looks
  for the two in each 5600 octets of the text before it decodes them, so `TWFu+`
  gives nothing there and `Man` here. Both say `invalid input`.
- **A reader that goes away.** GNU dies of SIGPIPE. Ken ignores that signal, so
  the tool prints `basenc: write error: Broken pipe` and exits 1.
- **Closed standard streams.** A closed standard input reads as empty, a closed
  standard output takes every write, and the exit is 0. GNU prints
  `Bad file descriptor` for either and exits 1.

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
  back from every other form. It writes up to 4,068 octets in base16, 1,412 in each
  form of base2 and 16,156 in z85. With four more it prints `ken native trap:
  capacity exhausted: invocation nodes: limit 65536, requested 65537` and ends by
  SIGABRT. Up to there its output equals GNU's. The rows of this tool's test run it
  under `ken run` only, which has no such limit.
- **Time.** With the debug build of `ken`, checking the program took about 12 s of
  processor time, and then each octet of the input 1 to 2 ms, and 4 ms for the
  eight symbols of base2.
- **Copied code.** The option loop follows `examples/shuf`, and the long names
  `examples/cat`. No catalog package holds an option parser.
