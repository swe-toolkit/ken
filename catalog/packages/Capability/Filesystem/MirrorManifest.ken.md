# `Capability.Filesystem.MirrorManifest` — mirror action lines

The action-line codec works on `List Char`. A copy line ends with a checksum
field; parsing from the right keeps a ` checksum=` substring in a path from
being mistaken for the field delimiter. `parse_render_manifest_line` recovers
both fields of a rendered copy line when the checksum text is all decimal.
This structural law permits empty checksum text; a verifier must still check
that the field equals the computed checksum text.

```ken
import Core.Logic.Transport (cong, trans)

import Core.Classes.LawfulClasses (IsTrue, bool_and, charToInt, intToChar)

import Data.Collections.Derived (list_append)

import Capability.Parsing.Numeric (is_decimal, all_decimal)

pub data ManifestLine : Type where {
  ManifestPruneFile : (display : List Char) → ManifestLine;
  ManifestPruneDirectory : (display : List Char) → ManifestLine;
  ManifestMakeDirectory : (display : List Char) → ManifestLine;
  ManifestDirectoryMode : (display : List Char) → ManifestLine;
  ManifestRefuse : (display : List Char) → ManifestLine;
  ManifestCopy : (display : List Char) → (checksum_text : List Char) → ManifestLine
}

export ManifestPruneFile,
  ManifestPruneDirectory,
  ManifestMakeDirectory,
  ManifestDirectoryMode,
  ManifestRefuse,
  ManifestCopy

pub fn render_manifest_line (line : ManifestLine) : List Char =
  match line {
    ManifestPruneFile display ↦ list_append Char (string_to_list_char "prune-file ") display;
    ManifestPruneDirectory display ↦
      list_append Char (string_to_list_char "prune-directory ") display;
    ManifestMakeDirectory display ↦ list_append Char (string_to_list_char "mkdir ") display;
    ManifestDirectoryMode display ↦
      list_append Char (string_to_list_char "directory-mode ") display;
    ManifestRefuse display ↦ list_append Char (string_to_list_char "refuse ") display;
    ManifestCopy display digits ↦
      list_append
        Char
        (string_to_list_char "copy ")
        (list_append Char display (list_append Char (string_to_list_char " checksum=") digits))
  }

pub fn parse_manifest_line (text : List Char) : Option ManifestLine =
  match strip_prefix (string_to_list_char "prune-file ") text {
    Some display ↦ Some ManifestLine (ManifestPruneFile display);
    None ↦
      match strip_prefix (string_to_list_char "prune-directory ") text {
        Some display ↦ Some ManifestLine (ManifestPruneDirectory display);
        None ↦
          match strip_prefix (string_to_list_char "mkdir ") text {
            Some display ↦ Some ManifestLine (ManifestMakeDirectory display);
            None ↦
              match strip_prefix (string_to_list_char "directory-mode ") text {
                Some display ↦ Some ManifestLine (ManifestDirectoryMode display);
                None ↦
                  match strip_prefix (string_to_list_char "refuse ") text {
                    Some display ↦ Some ManifestLine (ManifestRefuse display);
                    None ↦
                      match strip_prefix (string_to_list_char "copy ") text {
                        Some rest ↦ copy_of (split_line rest);
                        None ↦ None ManifestLine
                      }
                  }
              }
          }
      }
  }

pub fn manifest_checksum_decimal (line : ManifestLine) : Bool =
  match line {
    ManifestPruneFile display ↦ True;
    ManifestPruneDirectory display ↦ True;
    ManifestMakeDirectory display ↦ True;
    ManifestDirectoryMode display ↦ True;
    ManifestRefuse display ↦ True;
    ManifestCopy display digits ↦ all_decimal digits
  }

pub theorem parse_render_manifest_line
      (line : ManifestLine)
    : IsTrue (manifest_checksum_decimal line)
      → Equal
        (Option ManifestLine)
        (parse_manifest_line (render_manifest_line line))
        (Some ManifestLine line) =
  match line {
    ManifestPruneFile display ↦ λh. Refl;
    ManifestPruneDirectory display ↦ λh. Refl;
    ManifestMakeDirectory display ↦ λh. Refl;
    ManifestDirectoryMode display ↦ λh. Refl;
    ManifestRefuse display ↦ λh. Refl;
    ManifestCopy display digits ↦
      λh.
        cong
          Split
          (Option ManifestLine)
          (split_line (list_append Char display (list_append Char checksum_separator digits)))
          (SplitFound display digits)
          copy_of
          (split_found display digits h)
  }

const checksum_separator : List Char = string_to_list_char " checksum="

fn char_same (a : Char) (b : Char) : Bool =
  bool_and (leq_int (charToInt a) (charToInt b)) (leq_int (charToInt b) (charToInt a))

fn strip_prefix (prefix : List Char) (text : List Char) : Option (List Char) =
  match prefix {
    Nil ↦ Some (List Char) text;
    Cons p ps ↦
      match text {
        Nil ↦ None (List Char);
        Cons c rest ↦
          match char_same p c {
            True ↦ strip_prefix ps rest;
            False ↦ None (List Char)
          }
      }
  }

data Split : Type where {
  SplitDigits : (digits : List Char) → Split;
  SplitSeparator : (pending : List Char) → (digits : List Char) → Split;
  SplitFound : (display : List Char) → (digits : List Char) → Split;
  SplitFail : Split
}

const separator_reversed : List Char = string_to_list_char "=muskcehc "

fn separator_step (c : Char) (pending : List Char) (digits : List Char) : Split =
  match pending {
    Nil ↦ SplitFail;
    Cons p ps ↦
      match char_same c p {
        True ↦
          match ps {
            Nil ↦ SplitFound (Nil Char) digits;
            Cons q qs ↦ SplitSeparator ps digits
          };
        False ↦ SplitFail
      }
  }

fn digits_or_separator (flag : Bool) (c : Char) (digits : List Char) : Split =
  match flag {
    True ↦ SplitDigits (Cons Char c digits);
    False ↦ separator_step c separator_reversed digits
  }

fn split_step (c : Char) (state : Split) : Split =
  match state {
    SplitDigits digits ↦ digits_or_separator (is_decimal c) c digits;
    SplitSeparator pending digits ↦ separator_step c pending digits;
    SplitFound display digits ↦ SplitFound (Cons Char c display) digits;
    SplitFail ↦ SplitFail
  }

fn split_line (text : List Char) : Split =
  match text {
    Nil ↦ SplitDigits (Nil Char);
    Cons c rest ↦ split_step c (split_line rest)
  }

fn split_over (prefix : List Char) (state : Split) : Split =
  match prefix {
    Nil ↦ state;
    Cons c rest ↦ split_step c (split_over rest state)
  }

fn copy_of (state : Split) : Option ManifestLine =
  match state {
    SplitDigits digits ↦ None ManifestLine;
    SplitSeparator pending digits ↦ None ManifestLine;
    SplitFound display digits ↦ Some ManifestLine (ManifestCopy display digits);
    SplitFail ↦ None ManifestLine
  }

theorem split_line_append
      (xs : List Char) (ys : List Char)
    : Equal Split (split_line (list_append Char xs ys)) (split_over xs (split_line ys)) =
  match xs {
    Nil ↦ Refl;
    Cons c rest ↦
      cong
        Split
        Split
        (split_line (list_append Char rest ys))
        (split_over rest (split_line ys))
        (split_step c)
        (split_line_append rest ys)
  }

theorem digit_step
      (c : Char) (digits : List Char) (flag : Bool)
    : Equal Bool flag True
      → Equal Split (digits_or_separator flag c digits) (SplitDigits (Cons Char c digits)) =
  match flag {
    True ↦ λh. Refl;
    False ↦ λh. absurd h
  }

theorem digits_split
      (digits : List Char)
    : Equal Bool (all_decimal digits) True
      → Equal Split (split_line digits) (SplitDigits digits) =
  match digits {
    Nil ↦ λh. cong (List Char) Split (Nil Char) (Nil Char) SplitDigits Proved;
    Cons c rest ↦
      λh.
        trans
          Split
          (split_step c (split_line rest))
          (split_step c (SplitDigits rest))
          (SplitDigits (Cons Char c rest))
          (cong
            Split
            Split
            (split_line rest)
            (SplitDigits rest)
            (split_step c)
            (digits_split
              rest
              ((proof right for bool_and) (is_decimal c) (all_decimal rest) h)))
          (digit_step
            c
            rest
            (is_decimal c)
            ((proof left for bool_and) (is_decimal c) (all_decimal rest) h))
  }

theorem split_found
      (display : List Char) (digits : List Char)
    : Equal Bool (all_decimal digits) True
      → Equal Split
        (split_line (list_append Char display (list_append Char checksum_separator digits)))
        (SplitFound display digits) =
  match display {
    Nil ↦
      λh.
        trans
          Split
          (split_line (list_append Char checksum_separator digits))
          (split_over checksum_separator (split_line digits))
          (SplitFound (Nil Char) digits)
          (split_line_append checksum_separator digits)
          (cong
            Split
            Split
            (split_line digits)
            (SplitDigits digits)
            (split_over checksum_separator)
            (digits_split digits h));
    Cons c rest ↦
      λh.
        cong
          Split
          Split
          (split_line (list_append Char rest (list_append Char checksum_separator digits)))
          (SplitFound rest digits)
          (split_step c)
          (split_found rest digits h)
  }
```

## Path display

Printable ASCII other than backslash is written literally. All other bytes
are written as `\x` and two lowercase hexadecimal digits. The decoder
rejects malformed escapes and non-printable literal characters. This codec
only changes the spelling; it does not validate a filesystem path.

There is no checked path round-trip law here. The attempted plain-path proof
stops at the open `intToChar` conversion: in the true branch of
`inRangeBool n`, `intToChar n` and `Some Char n` do not convert. The
hexadecimal arm would additionally need integer division and remainder
facts. The codec adds no such facts.

```ken
pub fn display_path (path : List UInt8) : List Char =
  match path {
    Nil ↦ Nil Char;
    Cons b rest ↦
      match plain_glyph (uint8_to_int b) {
        Some c ↦ Cons Char c (display_path rest);
        None ↦ list_append Char (escape_byte (uint8_to_int b)) (display_path rest)
      }
  }

pub fn unescape_path (display : List Char) : Option (List UInt8) =
  match display {
    Nil ↦ Some (List UInt8) (Nil UInt8);
    Cons c rest ↦
      match plain_code (charToInt c) {
        True ↦ decoded_prepend (int_to_uint8_raw (charToInt c)) (unescape_path rest);
        False ↦
          match eq_int (charToInt c) (92 : Int) {
            False ↦ None (List UInt8);
            True ↦
              match rest {
                Nil ↦ None (List UInt8);
                Cons marker escaped ↦
                  match escaped {
                    Nil ↦ None (List UInt8);
                    Cons high low_and_rest ↦
                      match low_and_rest {
                        Nil ↦ None (List UInt8);
                        Cons low tail ↦
                          match eq_int (charToInt marker) (120 : Int) {
                            False ↦ None (List UInt8);
                            True ↦ decode_escape high low (unescape_path tail)
                          }
                      }
                  }
              }
          }
      }
  }

pub fn path_plain (path : List UInt8) : Bool =
  match path {
    Nil ↦ True;
    Cons b rest ↦ bool_and (plain_code (uint8_to_int b)) (path_plain rest)
  }

fn plain_code (n : Int) : Bool =
  bool_and
    (leq_int (32 : Int) n)
    (bool_and
      (leq_int n (126 : Int))
      (match leq_int n (91 : Int) {
        True ↦ True;
        False ↦ leq_int (93 : Int) n
      }))

fn plain_glyph (n : Int) : Option Char =
  match plain_code n {
    True ↦ intToChar n;
    False ↦ None Char
  }

fn hex_glyph (n : Int) : List Char =
  match intToChar (hex_code n) {
    None ↦ Nil Char;
    Some c ↦ Cons Char c (Nil Char)
  }

fn hex_code (n : Int) : Int =
  match leq_int n (9 : Int) {
    True ↦ add_int (48 : Int) n;
    False ↦ add_int (87 : Int) n
  }

fn escape_byte (n : Int) : List Char =
  list_append
    Char
    (string_to_list_char "\\x")
    (list_append Char (hex_glyph (div_int n (16 : Int))) (hex_glyph (mod_int n (16 : Int))))

fn hex_value (c : Char) : Option Int =
  match is_decimal c {
    True ↦ Some Int (sub_int (charToInt c) (48 : Int));
    False ↦
      match bool_and (leq_int (97 : Int) (charToInt c)) (leq_int (charToInt c) (102 : Int)) {
        True ↦ Some Int (sub_int (charToInt c) (87 : Int));
        False ↦ None Int
      }
  }

fn decoded_prepend (byte : UInt8) (rest : Option (List UInt8)) : Option (List UInt8) =
  match rest {
    None ↦ None (List UInt8);
    Some bytes ↦ Some (List UInt8) (Cons UInt8 byte bytes)
  }

fn decode_escape (high : Char) (low : Char) (rest : Option (List UInt8)) : Option (List UInt8) =
  match hex_value high {
    None ↦ None (List UInt8);
    Some h ↦
      match hex_value low {
        None ↦ None (List UInt8);
        Some l ↦ decoded_prepend (int_to_uint8_raw (add_int (mul_int h (16 : Int)) l)) rest
      }
  }
```
