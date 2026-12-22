# File mode text

Render the twelve mode bits as symbolic permissions or as octal digits.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A file mode has nine permission bits and three special bits. The symbolic
form makes individual permissions visible as in `ls -l`; the octal form
encodes the same bits compactly as in `stat -c %a`. Neither renderer reads
metadata or chooses how to display an absent mode.

## Definition

The four triples in `MkModeBits` are special, owner, group, and other.
Within the special triple the flags are set-user-ID, set-group-ID, and
sticky. The other three triples are read, write, and execute. Each triple
is one octal digit with weights 4, 2, and 1.

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_not, bool_or)

import Core.Logic.Conjunction (and, and_fst, and_intro, and_snd)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (bytes_nat_length)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add, mul)

pub data ModeTriple = MkModeTriple Bool Bool Bool

export MkModeTriple

pub data ModeBits = MkModeBits ModeTriple ModeTriple ModeTriple ModeTriple

export MkModeBits

pub fn mode_symbolic (kind : FileKind) (mode : ModeBits) : Bytes =
  list_to_bytes (symbolic_list kind mode)

pub fn mode_octal (mode : ModeBits) : Bytes = list_to_bytes (octal_list mode)

pub fn mode_bits_from_int (n : Int) : Option ModeBits =
  match bool_and (leq_int (0 : Int) n) (leq_int n (4095 : Int)) {
    True ↦ Some ModeBits (split_special (take_triple (2048 : Int) (1024 : Int) (512 : Int) n));
    False ↦ None ModeBits
  }

data TripleRest = MkTripleRest ModeTriple Int

data BitRest = MkBitRest Bool Int

fn take_bit (weight : Int) (n : Int) : BitRest =
  match leq_int weight n {
    True ↦ MkBitRest True (sub_int n weight);
    False ↦ MkBitRest False n
  }

fn take_triple (four : Int) (two : Int) (one_ : Int) (n : Int) : TripleRest =
  match take_bit four n {
    MkBitRest a after_a ↦
      match take_bit two after_a {
        MkBitRest b after_b ↦
          match take_bit one_ after_b {
            MkBitRest c after_c ↦ MkTripleRest (MkModeTriple a b c) after_c
          }
      }
  }

fn split_special (first : TripleRest) : ModeBits =
  match first {
    MkTripleRest special n1 ↦
      match take_triple (256 : Int) (128 : Int) (64 : Int) n1 {
        MkTripleRest owner n2 ↦
          match take_triple (32 : Int) (16 : Int) (8 : Int) n2 {
            MkTripleRest group n3 ↦
              match take_triple (4 : Int) (2 : Int) (1 : Int) n3 {
                MkTripleRest other n4 ↦ MkModeBits special owner group other
              }
          }
      }
  }

fn symbolic_list (kind : FileKind) (mode : ModeBits) : List UInt8 =
  match mode {
    MkModeBits special owner group other ↦
      match special {
        MkModeTriple setuid setgid sticky ↦
          Cons
            UInt8
            (kind_glyph kind)
            (columns
              False
              owner
              setuid
              (columns False group setgid (columns True other sticky (Nil UInt8))))
      }
  }

fn set_glyph (last : Bool) (execute : Bool) : UInt8 =
  match last {
    True ↦
      match execute {
        True ↦ (116 : UInt8);
        False ↦ (84 : UInt8)
      };
    False ↦
      match execute {
        True ↦ (115 : UInt8);
        False ↦ (83 : UInt8)
      }
  }

fn kind_glyph (kind : FileKind) : UInt8 =
  match kind {
    FileKind.KFile ↦ (45 : UInt8);
    FileKind.KDirectory ↦ (100 : UInt8);
    FileKind.KSymlink ↦ (108 : UInt8);
    FileKind.KOther ↦ (63 : UInt8);
    FileKind.KFifo ↦ (112 : UInt8);
    FileKind.KSocket ↦ (115 : UInt8);
    FileKind.KBlockDevice ↦ (98 : UInt8);
    FileKind.KCharDevice ↦ (99 : UInt8)
  }

fn flag_glyph (flag : Bool) (shown : UInt8) : UInt8 =
  match flag {
    True ↦ shown;
    False ↦ (45 : UInt8)
  }

fn execute_glyph (last : Bool) (execute : Bool) (extra : Bool) : UInt8 =
  match extra {
    False ↦ flag_glyph execute (120 : UInt8);
    True ↦ set_glyph last execute
  }

fn columns (last : Bool) (t : ModeTriple) (extra : Bool) (rest : List UInt8) : List UInt8 =
  match t {
    MkModeTriple r w x ↦
      Cons UInt8 (flag_glyph r (114 : UInt8))
      (Cons UInt8 (flag_glyph w (119 : UInt8))
      (Cons UInt8 (execute_glyph last x extra)
      rest))
  }

fn octal_digit (t : ModeTriple) : UInt8 =
  match t {
    MkModeTriple a b c ↦
      match a {
        False ↦
          match b {
            False ↦
              match c {
                False ↦ (48 : UInt8);
                True ↦ (49 : UInt8)
              };
            True ↦
              match c {
                False ↦ (50 : UInt8);
                True ↦ (51 : UInt8)
              }
          };
        True ↦
          match b {
            False ↦
              match c {
                False ↦ (52 : UInt8);
                True ↦ (53 : UInt8)
              };
            True ↦
              match c {
                False ↦ (54 : UInt8);
                True ↦ (55 : UInt8)
              }
          }
      }
  }

fn triple_is_zero (t : ModeTriple) : Bool =
  match t {
    MkModeTriple a b c ↦ bool_not (bool_or a (bool_or b c))
  }

fn octal_list (mode : ModeBits) : List UInt8 =
  match mode {
    MkModeBits special owner group other ↦ octal_from special owner group other
  }

fn octal_from
      (special : ModeTriple) (owner : ModeTriple) (group : ModeTriple) (other : ModeTriple)
    : List UInt8 =
  octal_first
    (triple_is_zero special)
    (triple_is_zero owner)
    (triple_is_zero group)
    special
    owner
    group
    other

fn octal_first
      (z1 : Bool)
      (z2 : Bool)
      (z3 : Bool)
      (special : ModeTriple)
      (owner : ModeTriple)
      (group : ModeTriple)
      (other : ModeTriple)
    : List UInt8 =
  match z1 {
    False ↦
      Cons UInt8 (octal_digit special)
      (Cons UInt8 (octal_digit owner)
      (Cons UInt8 (octal_digit group)
      (Cons UInt8 (octal_digit other)
      (Nil UInt8))));
    True ↦
      match z2 {
        False ↦
          Cons UInt8 (octal_digit owner)
          (Cons UInt8 (octal_digit group)
          (Cons UInt8 (octal_digit other)
          (Nil UInt8)));
        True ↦
          match z3 {
            False ↦ Cons UInt8 (octal_digit group) (Cons UInt8 (octal_digit other) (Nil UInt8));
            True ↦ Cons UInt8 (octal_digit other) (Nil UInt8)
          }
      }
  }
```

## Using it

For a client of `file_metadata` or `resourceMetadata`, match on
`metadata_mode` of `Data.Filesystem.Metadata` before rendering. An absent
mode is not mode zero. For `Some n`, call `mode_bits_from_int n` and render the
resulting `ModeBits`. For example, decimal 2541 (octal `4755`) renders as
`-rwsr-xr-x` for `FileKind.KFile` and as `4755` in octal. For
`FileKind.KSocket` the same mode renders as `srwsr-xr-x`, with octal
unchanged. `FileKind.KOther`, a type the host does not name, gives `?`.

## Laws & proofs

The proofs use the byte-list view of the actual rendered buffers. Length
and printability follow column by column. The inverse checks separate the
kind from the three permission columns and recover both the execute and
the special bit from the execute glyph. That inverse gives injectivity.
For octal readback, the eight digit cases agree with their triple values;
folding the digits recovers the mode value, and skipping leading zero
triples changes neither that value nor the single-digit spelling of zero.

```ken
pub const mode_width : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))

theorem symbolic_view
      (kind : FileKind) (mode : ModeBits)
    : Equal (List UInt8) (bytes_to_list (mode_symbolic kind mode)) (symbolic_list kind mode) =
  list_bytes_roundtrip (symbolic_list kind mode)

theorem symbolic_list_length
      (kind : FileKind) (mode : ModeBits)
    : Equal Nat (length UInt8 (symbolic_list kind mode)) mode_width =
  match mode {
    MkModeBits special owner group other ↦
      match special {
        MkModeTriple u g t ↦
          match owner {
            MkModeTriple a b c ↦
              match group {
                MkModeTriple d e f ↦
                  match other {
                    MkModeTriple h i j ↦ Proved
                  }
              }
          }
      }
  }

pub theorem mode_symbolic_length
      (kind : FileKind) (mode : ModeBits)
    : Equal Nat (bytes_nat_length (mode_symbolic kind mode)) mode_width =
  trans
    Nat
    (length UInt8 (bytes_to_list (mode_symbolic kind mode)))
    (length UInt8 (symbolic_list kind mode))
    mode_width
    (cong
      (List UInt8)
      Nat
      (bytes_to_list (mode_symbolic kind mode))
      (symbolic_list kind mode)
      (length UInt8)
      (symbolic_view kind mode))
    (symbolic_list_length kind mode)

fn byte_is (code : Int) (b : UInt8) : Bool = eq_int (uint8_to_int b) code

fn mode_byte_printable (b : UInt8) : Bool =
  bool_and (leq_int (32 : Int) (uint8_to_int b)) (leq_int (uint8_to_int b) (126 : Int))

pub fn mode_all_printable (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ True;
    Cons b rest ↦ bool_and (mode_byte_printable b) (mode_all_printable rest)
  }

theorem columns_printable
      (last : Bool) (t : ModeTriple) (extra : Bool) (rest : List UInt8)
    : IsTrue (mode_all_printable rest)
      → IsTrue (mode_all_printable (columns last t extra rest)) =
  match t {
    MkModeTriple a b c ↦
      match last {
        True ↦
          match a {
            True ↦
              match b {
                True ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      };
                    False ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      }
                  };
                False ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      };
                    False ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      }
                  }
              };
            False ↦
              match b {
                True ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      };
                    False ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      }
                  };
                False ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      };
                    False ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      }
                  }
              }
          };
        False ↦
          match a {
            True ↦
              match b {
                True ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      };
                    False ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      }
                  };
                False ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      };
                    False ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      }
                  }
              };
            False ↦
              match b {
                True ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      };
                    False ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      }
                  };
                False ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      };
                    False ↦
                      match extra {
                        True ↦ λh. h;
                        False ↦ λh. h
                      }
                  }
              }
          }
      }
  }

theorem kind_printable
      (kind : FileKind) (rest : List UInt8)
    : IsTrue (mode_all_printable rest)
      → IsTrue (mode_all_printable (Cons UInt8 (kind_glyph kind) rest)) =
  match kind {
    FileKind.KFile ↦ λh. h;
    FileKind.KDirectory ↦ λh. h;
    FileKind.KSymlink ↦ λh. h;
    FileKind.KOther ↦ λh. h;
    FileKind.KFifo ↦ λh. h;
    FileKind.KSocket ↦ λh. h;
    FileKind.KBlockDevice ↦ λh. h;
    FileKind.KCharDevice ↦ λh. h
  }

theorem symbolic_list_printable
      (kind : FileKind) (mode : ModeBits)
    : IsTrue (mode_all_printable (symbolic_list kind mode)) =
  match mode {
    MkModeBits special owner group other ↦
      match special {
        MkModeTriple u g t ↦
          kind_printable
            kind
            (columns False owner u (columns False group g (columns True other t (Nil UInt8))))
            (columns_printable
              False
              owner
              u
              (columns False group g (columns True other t (Nil UInt8)))
              (columns_printable
                False
                group
                g
                (columns True other t (Nil UInt8))
                (columns_printable True other t (Nil UInt8) Proved)))
      }
  }

pub theorem mode_symbolic_printable
      (kind : FileKind) (mode : ModeBits)
    : IsTrue (mode_all_printable (bytes_to_list (mode_symbolic kind mode))) =
  trans
    Bool
    (mode_all_printable (bytes_to_list (mode_symbolic kind mode)))
    (mode_all_printable (symbolic_list kind mode))
    True
    (cong
      (List UInt8)
      Bool
      (bytes_to_list (mode_symbolic kind mode))
      (symbolic_list kind mode)
      mode_all_printable
      (symbolic_view kind mode))
    (symbolic_list_printable kind mode)

fn read_flag (code : Int) (b : UInt8) : Option Bool =
  match byte_is code b {
    True ↦ Some Bool True;
    False ↦
      match byte_is (45 : Int) b {
        True ↦ Some Bool False;
        False ↦ None Bool
      }
  }

data Execute = MkExecute Bool Bool

fn read_execute (low : Int) (up : Int) (b : UInt8) : Option Execute =
  match byte_is (120 : Int) b {
    True ↦ Some Execute (MkExecute True False);
    False ↦
      match byte_is (45 : Int) b {
        True ↦ Some Execute (MkExecute False False);
        False ↦
          match byte_is low b {
            True ↦ Some Execute (MkExecute True True);
            False ↦
              match byte_is up b {
                True ↦ Some Execute (MkExecute False True);
                False ↦ None Execute
              }
          }
      }
  }

fn low_code (last : Bool) : Int =
  match last {
    True ↦ (116 : Int);
    False ↦ (115 : Int)
  }

fn up_code (last : Bool) : Int =
  match last {
    True ↦ (84 : Int);
    False ↦ (83 : Int)
  }

data Columns = MkColumns ModeTriple Bool (List UInt8)

fn some_columns
      (read : Option Bool) (write : Option Bool) (execute : Option Execute) (rest : List UInt8)
    : Option Columns =
  match read {
    None ↦ None Columns;
    Some r ↦
      match write {
        None ↦ None Columns;
        Some w ↦
          match execute {
            None ↦ None Columns;
            Some e ↦
              match e {
                MkExecute x extra ↦ Some Columns (MkColumns (MkModeTriple r w x) extra rest)
              }
          }
      }
  }

fn read_columns (last : Bool) (xs : List UInt8) : Option Columns =
  match xs {
    Nil ↦ None Columns;
    Cons b1 xs1 ↦
      match xs1 {
        Nil ↦ None Columns;
        Cons b2 xs2 ↦
          match xs2 {
            Nil ↦ None Columns;
            Cons b3 rest ↦
              some_columns
                (read_flag (114 : Int) b1)
                (read_flag (119 : Int) b2)
                (read_execute (low_code last) (up_code last) b3)
                rest
          }
      }
  }

theorem columns_back
      (last : Bool) (t : ModeTriple) (extra : Bool) (rest : List UInt8)
    : Equal
        (Option Columns)
        (read_columns last (columns last t extra rest))
        (Some Columns (MkColumns t extra rest)) =
  match t {
    MkModeTriple a b c ↦
      match last {
        True ↦
          match a {
            True ↦
              match b {
                True ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      };
                    False ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      }
                  };
                False ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      };
                    False ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      }
                  }
              };
            False ↦
              match b {
                True ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      };
                    False ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      }
                  };
                False ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      };
                    False ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      }
                  }
              }
          };
        False ↦
          match a {
            True ↦
              match b {
                True ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      };
                    False ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      }
                  };
                False ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      };
                    False ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      }
                  }
              };
            False ↦
              match b {
                True ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      };
                    False ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      }
                  };
                False ↦
                  match c {
                    True ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      };
                    False ↦
                      match extra {
                        True ↦ Refl;
                        False ↦ Refl
                      }
                  }
              }
          }
      }
  }

fn digit_value (b : UInt8) : Option Nat =
  match byte_is (48 : Int) b {
    True ↦ Some Nat Zero;
    False ↦
      match byte_is (49 : Int) b {
        True ↦ Some Nat (triple_value (MkModeTriple False False True));
        False ↦
          match byte_is (50 : Int) b {
            True ↦ Some Nat (triple_value (MkModeTriple False True False));
            False ↦
              match byte_is (51 : Int) b {
                True ↦ Some Nat (triple_value (MkModeTriple False True True));
                False ↦
                  match byte_is (52 : Int) b {
                    True ↦ Some Nat (triple_value (MkModeTriple True False False));
                    False ↦
                      match byte_is (53 : Int) b {
                        True ↦ Some Nat (triple_value (MkModeTriple True False True));
                        False ↦
                          match byte_is (54 : Int) b {
                            True ↦ Some Nat (triple_value (MkModeTriple True True False));
                            False ↦
                              match byte_is (55 : Int) b {
                                True ↦ Some Nat (triple_value (MkModeTriple True True True));
                                False ↦ None Nat
                              }
                          }
                      }
                  }
              }
          }
      }
  }

const two : Nat = Suc (Suc Zero)

const eight : Nat = add (add two two) (add two two)

fn bit_value (flag : Bool) (weight : Nat) : Nat =
  match flag {
    True ↦ weight;
    False ↦ Zero
  }

fn triple_value (t : ModeTriple) : Nat =
  match t {
    MkModeTriple a b c ↦
      add (bit_value a (add two two)) (add (bit_value b two) (bit_value c (Suc Zero)))
  }

pub fn mode_value (mode : ModeBits) : Nat =
  match mode {
    MkModeBits special owner group other ↦
      add
        (mul
          (add
            (mul (add (mul (triple_value special) eight) (triple_value owner)) eight)
            (triple_value group))
          eight)
        (triple_value other)
  }

theorem digit_back
      (t : ModeTriple)
    : Equal (Option Nat) (digit_value (octal_digit t)) (Some Nat (triple_value t)) =
  match t {
    MkModeTriple a b c ↦
      match a {
        True ↦
          match b {
            True ↦
              match c {
                True ↦ Proved;
                False ↦ Proved
              };
            False ↦
              match c {
                True ↦ Proved;
                False ↦ Proved
              }
          };
        False ↦
          match b {
            True ↦
              match c {
                True ↦ Proved;
                False ↦ Proved
              };
            False ↦
              match c {
                True ↦ Proved;
                False ↦ Proved
              }
          }
      }
  }

fn read_step (acc : Nat) (digit : Option Nat) (next : Nat → Option Nat) : Option Nat =
  match digit {
    None ↦ None Nat;
    Some d ↦ next (add (mul acc eight) d)
  }

fn read_from (xs : List UInt8) (acc : Nat) : Option Nat =
  match xs {
    Nil ↦ Some Nat acc;
    Cons b rest ↦ read_step acc (digit_value b) (read_from rest)
  }

pub fn mode_octal_read (xs : List UInt8) : Option Nat =
  match xs {
    Nil ↦ None Nat;
    Cons b rest ↦ read_from (Cons UInt8 b rest) Zero
  }

theorem read_digit
      (t : ModeTriple) (rest : List UInt8) (acc : Nat)
    : Equal
        (Option Nat)
        (read_from (Cons UInt8 (octal_digit t) rest) acc)
        (read_from rest (add (mul acc eight) (triple_value t))) =
  cong
    (Option Nat)
    (Option Nat)
    (digit_value (octal_digit t))
    (Some Nat (triple_value t))
    (λd. read_step acc d (read_from rest))
    (digit_back t)

theorem read_lead
      (t : ModeTriple) (rest : List UInt8)
    : Equal
        (Option Nat)
        (read_from (Cons UInt8 (octal_digit t) rest) Zero)
        (read_from rest (triple_value t)) =
  match t {
    MkModeTriple a b c ↦
      match a {
        True ↦
          match b {
            True ↦
              match c {
                True ↦ Refl;
                False ↦ Refl
              };
            False ↦
              match c {
                True ↦ Refl;
                False ↦ Refl
              }
          };
        False ↦
          match b {
            True ↦
              match c {
                True ↦ Refl;
                False ↦ Refl
              };
            False ↦
              match c {
                True ↦ Refl;
                False ↦ Refl
              }
          }
      }
  }

theorem read_skip
      (t : ModeTriple) (rest : List UInt8)
    : Equal Bool (triple_is_zero t) True
      → Equal
        (Option Nat)
        (read_from (Cons UInt8 (octal_digit t) rest) Zero)
        (read_from rest Zero) =
  match t {
    MkModeTriple a b c ↦
      match a {
        True ↦ λh. absurd h;
        False ↦
          match b {
            True ↦ λh. absurd h;
            False ↦
              match c {
                True ↦ λh. absurd h;
                False ↦ λh. Refl
              }
          }
      }
  }

fn full_list (s : ModeTriple) (o : ModeTriple) (g : ModeTriple) (u : ModeTriple) : List UInt8 =
  Cons UInt8 (octal_digit s) (octal_first True False False s o g u)

theorem first_reads
      (z1 : Bool)
      (z2 : Bool)
      (z3 : Bool)
      (s : ModeTriple)
      (o : ModeTriple)
      (g : ModeTriple)
      (u : ModeTriple)
    : Equal Bool (triple_is_zero s) z1
      → Equal Bool (triple_is_zero o) z2
      → Equal Bool (triple_is_zero g) z3
      → Equal
        (Option Nat)
        (read_from (full_list s o g u) Zero)
        (mode_octal_read (octal_first z1 z2 z3 s o g u)) =
  match z1 {
    False ↦ λh1 h2 h3. Refl;
    True ↦
      match z2 {
        False ↦ λh1 h2 h3. read_skip s (octal_first True False False s o g u) h1;
        True ↦
          match z3 {
            False ↦
              λh1 h2 h3.
                trans
                  (Option Nat)
                  (read_from (full_list s o g u) Zero)
                  (read_from (octal_first True False False s o g u) Zero)
                  (read_from (octal_first True True False s o g u) Zero)
                  (read_skip s (octal_first True False False s o g u) h1)
                  (read_skip o (octal_first True True False s o g u) h2);
            True ↦
              λh1 h2 h3.
                trans
                  (Option Nat)
                  (read_from (full_list s o g u) Zero)
                  (read_from (octal_first True False False s o g u) Zero)
                  (read_from (octal_first True True True s o g u) Zero)
                  (read_skip s (octal_first True False False s o g u) h1)
                  (trans
                    (Option Nat)
                    (read_from (octal_first True False False s o g u) Zero)
                    (read_from (octal_first True True False s o g u) Zero)
                    (read_from (octal_first True True True s o g u) Zero)
                    (read_skip o (octal_first True True False s o g u) h2)
                    (read_skip g (octal_first True True True s o g u) h3))
          }
      }
  }

fn shift (acc : Nat) (t : ModeTriple) : Nat = add (mul acc eight) (triple_value t)

theorem full_reads
      (s : ModeTriple) (o : ModeTriple) (g : ModeTriple) (u : ModeTriple)
    : Equal
        (Option Nat)
        (read_from (full_list s o g u) Zero)
        (Some Nat (mode_value (MkModeBits s o g u))) =
  trans
    (Option Nat)
    (read_from (full_list s o g u) Zero)
    (read_from (octal_first True False False s o g u) (triple_value s))
    (Some Nat (mode_value (MkModeBits s o g u)))
    (read_lead s (octal_first True False False s o g u))
    (trans
      (Option Nat)
      (read_from (octal_first True False False s o g u) (triple_value s))
      (read_from (octal_first True True False s o g u) (shift (triple_value s) o))
      (Some Nat (mode_value (MkModeBits s o g u)))
      (read_digit o (octal_first True True False s o g u) (triple_value s))
      (trans
        (Option Nat)
        (read_from (octal_first True True False s o g u) (shift (triple_value s) o))
        (read_from (octal_first True True True s o g u) (shift (shift (triple_value s) o) g))
        (Some Nat (mode_value (MkModeBits s o g u)))
        (read_digit g (octal_first True True True s o g u) (shift (triple_value s) o))
        (read_digit u (Nil UInt8) (shift (shift (triple_value s) o) g))))

theorem octal_list_reads
      (mode : ModeBits)
    : Equal (Option Nat) (mode_octal_read (octal_list mode)) (Some Nat (mode_value mode)) =
  match mode {
    MkModeBits s o g u ↦
      trans
        (Option Nat)
        (mode_octal_read (octal_from s o g u))
        (read_from (full_list s o g u) Zero)
        (Some Nat (mode_value (MkModeBits s o g u)))
        (sym
          (Option Nat)
          (read_from (full_list s o g u) Zero)
          (mode_octal_read (octal_from s o g u))
          (first_reads
            (triple_is_zero s)
            (triple_is_zero o)
            (triple_is_zero g)
            s
            o
            g
            u
            Refl
            Refl
            Refl))
        (full_reads s o g u)
  }

pub theorem mode_octal_readback
      (mode : ModeBits)
    : Equal
        (Option Nat)
        (mode_octal_read (bytes_to_list (mode_octal mode)))
        (Some Nat (mode_value mode)) =
  trans
    (Option Nat)
    (mode_octal_read (bytes_to_list (mode_octal mode)))
    (mode_octal_read (octal_list mode))
    (Some Nat (mode_value mode))
    (cong
      (List UInt8)
      (Option Nat)
      (bytes_to_list (mode_octal mode))
      (octal_list mode)
      mode_octal_read
      (list_bytes_roundtrip (octal_list mode)))
    (octal_list_reads mode)

fn read_kind (b : UInt8) : Option FileKind =
  match byte_is (45 : Int) b {
    True ↦ Some FileKind FileKind.KFile;
    False ↦
      match byte_is (100 : Int) b {
        True ↦ Some FileKind FileKind.KDirectory;
        False ↦
          match byte_is (108 : Int) b {
            True ↦ Some FileKind FileKind.KSymlink;
            False ↦
              match byte_is (63 : Int) b {
                True ↦ Some FileKind FileKind.KOther;
                False ↦
                  match byte_is (112 : Int) b {
                    True ↦ Some FileKind FileKind.KFifo;
                    False ↦
                      match byte_is (115 : Int) b {
                        True ↦ Some FileKind FileKind.KSocket;
                        False ↦
                          match byte_is (98 : Int) b {
                            True ↦ Some FileKind FileKind.KBlockDevice;
                            False ↦
                              match byte_is (99 : Int) b {
                                True ↦ Some FileKind FileKind.KCharDevice;
                                False ↦ None FileKind
                              }
                          }
                      }
                  }
              }
          }
      }
  }

theorem kind_back
      (kind : FileKind)
    : Equal (Option FileKind) (read_kind (kind_glyph kind)) (Some FileKind kind) =
  match kind {
    FileKind.KFile ↦ Proved;
    FileKind.KDirectory ↦ Proved;
    FileKind.KSymlink ↦ Proved;
    FileKind.KOther ↦ Proved;
    FileKind.KFifo ↦ Proved;
    FileKind.KSocket ↦ Proved;
    FileKind.KBlockDevice ↦ Proved;
    FileKind.KCharDevice ↦ Proved
  }

pub data ModeShown = MkModeShown FileKind ModeBits

export MkModeShown

fn shown_kind (shown : ModeShown) : FileKind =
  match shown {
    MkModeShown kind mode ↦ kind
  }

fn shown_mode (shown : ModeShown) : ModeBits =
  match shown {
    MkModeShown kind mode ↦ mode
  }

fn then_columns
      (read : Option Columns) (next : ModeTriple → Bool → List UInt8 → Option ModeShown)
    : Option ModeShown =
  match read {
    None ↦ None ModeShown;
    Some c ↦
      match c {
        MkColumns t extra rest ↦ next t extra rest
      }
  }

fn finish
      (kind : FileKind)
      (owner : ModeTriple)
      (u : Bool)
      (group : ModeTriple)
      (g : Bool)
      (other : ModeTriple)
      (t : Bool)
      (rest : List UInt8)
    : Option ModeShown =
  match rest {
    Nil ↦ Some ModeShown (MkModeShown kind (MkModeBits (MkModeTriple u g t) owner group other));
    Cons b more ↦ None ModeShown
  }

fn read_other
      (kind : FileKind)
      (owner : ModeTriple)
      (u : Bool)
      (group : ModeTriple)
      (g : Bool)
      (rest : List UInt8)
    : Option ModeShown =
  then_columns (read_columns True rest) (finish kind owner u group g)

fn read_group
      (kind : FileKind) (owner : ModeTriple) (u : Bool) (rest : List UInt8)
    : Option ModeShown =
  then_columns (read_columns False rest) (read_other kind owner u)

fn read_owner (xs : List UInt8) (kind : Option FileKind) : Option ModeShown =
  match kind {
    None ↦ None ModeShown;
    Some k ↦ then_columns (read_columns False xs) (read_group k)
  }

pub fn mode_symbolic_read (xs : List UInt8) : Option ModeShown =
  match xs {
    Nil ↦ None ModeShown;
    Cons b rest ↦ read_owner rest (read_kind b)
  }

theorem step_back
      (last : Bool)
      (t : ModeTriple)
      (extra : Bool)
      (rest : List UInt8)
      (next : ModeTriple → Bool → List UInt8 → Option ModeShown)
    : Equal
        (Option ModeShown)
        (then_columns (read_columns last (columns last t extra rest)) next)
        (next t extra rest) =
  cong
    (Option Columns)
    (Option ModeShown)
    (read_columns last (columns last t extra rest))
    (Some Columns (MkColumns t extra rest))
    (λc. then_columns c next)
    (columns_back last t extra rest)

theorem symbolic_list_reads
      (kind : FileKind) (mode : ModeBits)
    : Equal
        (Option ModeShown)
        (mode_symbolic_read (symbolic_list kind mode))
        (Some ModeShown (MkModeShown kind mode)) =
  match mode {
    MkModeBits special owner group other ↦
      match special {
        MkModeTriple u g t ↦
          let
            tail3 : List UInt8 = columns True other t (Nil UInt8);
            tail2 : List UInt8 = columns False group g tail3;
            tail1 : List UInt8 = columns False owner u tail2
          in
            trans
              (Option ModeShown)
              (read_owner tail1 (read_kind (kind_glyph kind)))
              (read_owner tail1 (Some FileKind kind))
              (Some
                ModeShown
                (MkModeShown kind (MkModeBits (MkModeTriple u g t) owner group other)))
              (cong
                (Option FileKind)
                (Option ModeShown)
                (read_kind (kind_glyph kind))
                (Some FileKind kind)
                (read_owner tail1)
                (kind_back kind))
              (trans
                (Option ModeShown)
                (read_owner tail1 (Some FileKind kind))
                (read_group kind owner u tail2)
                (Some
                  ModeShown
                  (MkModeShown kind (MkModeBits (MkModeTriple u g t) owner group other)))
                (step_back False owner u tail2 (read_group kind))
                (trans
                  (Option ModeShown)
                  (read_group kind owner u tail2)
                  (read_other kind owner u group g tail3)
                  (Some
                    ModeShown
                    (MkModeShown kind (MkModeBits (MkModeTriple u g t) owner group other)))
                  (step_back False group g tail3 (read_other kind owner u))
                  (step_back True other t (Nil UInt8) (finish kind owner u group g))))
      }
  }

pub theorem mode_symbolic_readback
      (kind : FileKind) (mode : ModeBits)
    : Equal
        (Option ModeShown)
        (mode_symbolic_read (bytes_to_list (mode_symbolic kind mode)))
        (Some ModeShown (MkModeShown kind mode)) =
  trans
    (Option ModeShown)
    (mode_symbolic_read (bytes_to_list (mode_symbolic kind mode)))
    (mode_symbolic_read (symbolic_list kind mode))
    (Some ModeShown (MkModeShown kind mode))
    (cong
      (List UInt8)
      (Option ModeShown)
      (bytes_to_list (mode_symbolic kind mode))
      (symbolic_list kind mode)
      mode_symbolic_read
      (symbolic_view kind mode))
    (symbolic_list_reads kind mode)

fn shown_or (fallback : ModeShown) (read : Option ModeShown) : ModeShown =
  match read {
    None ↦ fallback;
    Some shown ↦ shown
  }

theorem shown_equal
      (kind1 : FileKind)
      (mode1 : ModeBits)
      (kind2 : FileKind)
      (mode2 : ModeBits)
      (same : Equal Bytes (mode_symbolic kind1 mode1) (mode_symbolic kind2 mode2))
    : Equal
        (Option ModeShown)
        (Some ModeShown (MkModeShown kind1 mode1))
        (Some ModeShown (MkModeShown kind2 mode2)) =
  trans
    (Option ModeShown)
    (Some ModeShown (MkModeShown kind1 mode1))
    (mode_symbolic_read (bytes_to_list (mode_symbolic kind1 mode1)))
    (Some ModeShown (MkModeShown kind2 mode2))
    (sym
      (Option ModeShown)
      (mode_symbolic_read (bytes_to_list (mode_symbolic kind1 mode1)))
      (Some ModeShown (MkModeShown kind1 mode1))
      (mode_symbolic_readback kind1 mode1))
    (trans
      (Option ModeShown)
      (mode_symbolic_read (bytes_to_list (mode_symbolic kind1 mode1)))
      (mode_symbolic_read (bytes_to_list (mode_symbolic kind2 mode2)))
      (Some ModeShown (MkModeShown kind2 mode2))
      (cong
        Bytes
        (Option ModeShown)
        (mode_symbolic kind1 mode1)
        (mode_symbolic kind2 mode2)
        (λb. mode_symbolic_read (bytes_to_list b))
        same)
      (mode_symbolic_readback kind2 mode2))

pub theorem mode_symbolic_injective
      (kind1 : FileKind)
      (mode1 : ModeBits)
      (kind2 : FileKind)
      (mode2 : ModeBits)
      (same : Equal Bytes (mode_symbolic kind1 mode1) (mode_symbolic kind2 mode2))
    : and (Equal FileKind kind1 kind2) (Equal ModeBits mode1 mode2) =
  and_intro
    (Equal FileKind kind1 kind2)
    (Equal ModeBits mode1 mode2)
    (cong
      (Option ModeShown)
      FileKind
      (Some ModeShown (MkModeShown kind1 mode1))
      (Some ModeShown (MkModeShown kind2 mode2))
      (λr. shown_kind (shown_or (MkModeShown kind1 mode1) r))
      (shown_equal kind1 mode1 kind2 mode2 same))
    (cong
      (Option ModeShown)
      ModeBits
      (Some ModeShown (MkModeShown kind1 mode1))
      (Some ModeShown (MkModeShown kind2 mode2))
      (λr. shown_mode (shown_or (MkModeShown kind1 mode1) r))
      (shown_equal kind1 mode1 kind2 mode2 same))

const digit_zero : Int = (48 : Int)

pub fn mode_octal_shortest (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ False;
    Cons b rest ↦
      match rest {
        Nil ↦ True;
        Cons next more ↦ bool_not (byte_is digit_zero b)
      }
  }

theorem lead_not_zero
      (t : ModeTriple)
    : Equal Bool (triple_is_zero t) False
      → IsTrue (bool_not (byte_is digit_zero (octal_digit t))) =
  match t {
    MkModeTriple a b c ↦
      match a {
        True ↦
          match b {
            True ↦
              match c {
                True ↦ λh. Proved;
                False ↦ λh. Proved
              };
            False ↦
              match c {
                True ↦ λh. Proved;
                False ↦ λh. Proved
              }
          };
        False ↦
          match b {
            True ↦
              match c {
                True ↦ λh. Proved;
                False ↦ λh. Proved
              };
            False ↦
              match c {
                True ↦ λh. Proved;
                False ↦ λh. absurd h
              }
          }
      }
  }

theorem first_shortest
      (z1 : Bool)
      (z2 : Bool)
      (z3 : Bool)
      (s : ModeTriple)
      (o : ModeTriple)
      (g : ModeTriple)
      (u : ModeTriple)
    : Equal Bool (triple_is_zero s) z1
      → Equal Bool (triple_is_zero o) z2
      → Equal Bool (triple_is_zero g) z3
      → IsTrue (mode_octal_shortest (octal_first z1 z2 z3 s o g u)) =
  match z1 {
    False ↦ λh1 h2 h3. lead_not_zero s h1;
    True ↦
      match z2 {
        False ↦ λh1 h2 h3. lead_not_zero o h2;
        True ↦
          match z3 {
            False ↦ λh1 h2 h3. lead_not_zero g h3;
            True ↦ λh1 h2 h3. Proved
          }
      }
  }

theorem octal_list_shortest (mode : ModeBits) : IsTrue (mode_octal_shortest (octal_list mode)) =
  match mode {
    MkModeBits s o g u ↦
      first_shortest
        (triple_is_zero s)
        (triple_is_zero o)
        (triple_is_zero g)
        s
        o
        g
        u
        Refl
        Refl
        Refl
  }

pub theorem mode_octal_no_leading_zero
      (mode : ModeBits)
    : IsTrue (mode_octal_shortest (bytes_to_list (mode_octal mode))) =
  trans
    Bool
    (mode_octal_shortest (bytes_to_list (mode_octal mode)))
    (mode_octal_shortest (octal_list mode))
    True
    (cong
      (List UInt8)
      Bool
      (bytes_to_list (mode_octal mode))
      (octal_list mode)
      mode_octal_shortest
      (list_bytes_roundtrip (octal_list mode)))
    (octal_list_shortest mode)
```

## Design notes

`mode_bits_from_int` checks the full input before splitting it with fixed
thresholds and subtraction. It rejects negative values and values above
4095 rather than masking off high bits. Completion laws use the inductive
carrier, not `Int`: abstract arithmetic and ordering laws for `Int` are
postulate-only. The byte readers are law vocabulary, not mode operand
parsers. They do not accept a `chmod` or `mkdir` command-line grammar.

## References

- [File mode text](../../../../spec/50-stdlib/93-file-mode-text.md) defines
  the renderers, their boundary, and their completion laws.
- [File metadata](../../../../spec/30-surface/38-ffi-io.md) gives the
  `FileMetadata` field order and Linux `statx` mapping.
- [Mode text seed](../../../../conformance/stdlib/filesystem/seed-file-mode-text.md)
  records the GNU 9.7 binary observations and the derived kind cases.

## Trust & derivation

The public computation surface is `ModeTriple`, `ModeBits`, their
constructors, `mode_symbolic`, `mode_octal`, and `mode_bits_from_int`. The
section on laws defines the remaining public names used in the theorem
statements. The executable bridge uses the existing `leq_int` and
`sub_int` primitives. Finite cases and structural list reasoning derive the
six completion laws. Every law uses the existing `list_bytes_roundtrip`
axiom, directly or through a view or readback lemma; this package adds no
trusted declaration to `trusted_base()`.
