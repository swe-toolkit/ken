# `BasicRegex` — C-locale basic regular expressions over bytes

Read a basic regular expression, search a line, or explain a typed parse error.

## Contents

- [Motivation](#1-motivation)
- [Definition](#2-definition)
- [Using it](#3-using-it)
- [Laws & proofs](#4-laws--proofs)
- [Design notes](#5-design-notes)
- [References](#6-references)
- [Trust & derivation](#7-trust--derivation)

## 1. Motivation

A client such as `csplit` reads a pattern once and searches many lines. This
package parses byte patterns, decides whether a line contains a match, and
can return its leftmost-longest byte span. It uses the existing `Regex`
carrier and distinguishes consuming byte classes from tests between bytes.
I/O, line delimiters, and diagnostic context remain with the client.

## 2. Definition

The parser returns a `Regex (Item ByteClass)` or a typed error. `Only` is one
byte; `OneOf` is an inclusive range union, complemented if its flag is `True`.
The caller supplies a line without the line delimiter. Anchors and word edges
are zero-width; absent neighbours are distinct from an actual zero byte.

```ken
import Algorithm.FormalLanguages.Regex
  (Regex,
    Fail,
    Eps,
    Sym,
    Alt,
    Cat,
    Star,
    Split,
    MkSplit,
    Pieces,
    MkPieces,
    Infix,
    MkInfix,
    regex_lang,
    regex_search,
    PrefixOf,
    MkPrefixOf,
    regex_longest_prefix,
    regex_longest_prefix_sound,
    regex_longest_prefix_longest,
    regex_longest_prefix_none,
    regex_search_sound,
    regex_search_complete)

import Data.Collections.Derived (list_append, list_concat, list_all)

import Core.Logic.And (And, Both)

import Core.Logic.Or (Or, Inl, Inr)

import Core.Logic.Transport (cong, trans, sym)

import Core.Classes.LawfulClasses
  (bool_or,
    bool_and,
    bool_not,
    leq_nat,
    uint8_deceq_eq,
    uint8_deceq_sound,
    uint8_deceq_complete)

import Data.Numeric.Nat.Arithmetic (add, mul)

import Data.Numeric.Nat.Order
  (sub, leq_nat_add_mono, leq_nat_add_left_bound, leq_nat_add_right_bound, leq_nat_weaken_right)

import Data.Collections.List (length)

import Core.Logic.Compare (list_eq)

pub fn basic_regex_search (r : Regex (Item ByteClass)) (w : List UInt8) : Bool =
  search_line UInt8 ByteClass accepts_byte word_byte r w

pub fn basic_regex (pattern : List UInt8) : Result BasicRegexError (Regex (Item ByteClass)) =
  parse_by pattern (plain_pattern pattern)

pub data ByteClass = Only UInt8 | OneOf Bool (List (Pair UInt8 UInt8))

export Only, OneOf

fn in_ranges (b : Int) (rs : List (Pair UInt8 UInt8)) : Bool =
  match rs {
    Nil ↦ False;
    Cons range rest ↦
      bool_or
        (bool_and (leq_int (uint8_to_int range.1) b) (leq_int b (uint8_to_int range.2)))
        (in_ranges b rest)
  }

pub fn accepts_byte (cls : ByteClass) (b : UInt8) : Bool =
  match cls {
    Only t ↦ uint8_deceq_eq t b;
    OneOf neg rs ↦
      match neg {
        True ↦ bool_not (in_ranges (uint8_to_int b) rs);
        False ↦ in_ranges (uint8_to_int b) rs
      }
  }

fn letter (x : Int) : Bool =
  bool_or (bool_and (leq_int 65 x) (leq_int x 90)) (bool_and (leq_int 97 x) (leq_int x 122))

pub fn word_byte (b : UInt8) : Bool =
  let x : Int =
    uint8_to_int b
  in
    bool_or (letter x) (bool_or (eq_int x 95) (bool_and (leq_int 48 x) (leq_int x 57)))
```

### Language and occurrence evidence

A language takes its left neighbour, matched bytes, and right neighbour.
A concatenation gives each part its own boundary. Repetition records a
finite list of pieces in order, allowing empty pieces. `Occurrence` further
witnesses a prefix and suffix that put the match inside the supplied line.

```ken
pub data Edge = LineStart | LineEnd | WordStart | WordEnd | WordEdge | NotWordEdge

export LineStart, LineEnd, WordStart, WordEnd, WordEdge, NotWordEdge

pub data Item c = Take c | At Edge

export Take, At

pub fn next_neighbour (a : Type) (u : List a) (q : Option a) : Option a =
  match u {
    Nil ↦ q;
    Cons x _ ↦ Some a x
  }

pub fn previous_neighbour (a : Type) (p : Option a) (u : List a) : Option a =
  match u {
    Nil ↦ p;
    Cons x r ↦ previous_neighbour a (Some a x) r
  }

fn absent (a : Type) (p : Option a) : Bool =
  match p {
    None ↦ True;
    Some _ ↦ False
  }

fn worded (a : Type) (word : a → Bool) (p : Option a) : Bool =
  match p {
    None ↦ False;
    Some x ↦ word x
  }

fn differ (b : Bool) (d : Bool) : Bool =
  match b {
    True ↦ bool_not d;
    False ↦ d
  }

pub fn edge_holds (a : Type) (word : a → Bool) (e : Edge) (p : Option a) (q : Option a) : Bool =
  match e {
    LineStart ↦ absent a p;
    LineEnd ↦ absent a q;
    WordStart ↦ bool_and (bool_not (worded a word p)) (worded a word q);
    WordEnd ↦ bool_and (worded a word p) (bool_not (worded a word q));
    WordEdge ↦ differ (worded a word p) (worded a word q);
    NotWordEdge ↦ bool_not (differ (worded a word p) (worded a word q))
  }

pub data Joined
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (r : Option a → List a → Option a → Omega)
      (p : Option a)
      (u : List a)
      (q : Option a)
    : Type
    where {
  MkJoined :
    (v : List a)
    → (w : List a)
    → Equal (List a) (list_append a v w) u
    → l p v (next_neighbour a w q)
    → r (previous_neighbour a p v) w q
    → Joined a l r p u q
}

export MkJoined

pub fn repeat_chain
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (p : Option a)
      (ws : List (List a))
      (q : Option a)
    : Omega =
  match ws {
    Nil ↦ Equal Bool True True;
    Cons w rest ↦
      ‖ And
        (l p w (next_neighbour a (list_concat a rest) q))
        (repeat_chain a l (previous_neighbour a p w) rest q) ‖
  }

pub data Repeated
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (p : Option a)
      (u : List a)
      (q : Option a)
    : Type
    where {
  MkRepeated :
    (ws : List (List a))
    → Equal (List a) (list_concat a ws) u
    → repeat_chain a l p ws q
    → Repeated a l p u q
}

export MkRepeated

pub fn found_lang
      (a : Type) (c : Type) (has : c → a → Bool) (word : a → Bool) (r : Regex (Item c))
    : Option a → List a → Option a → Omega =
  match r {
    Fail ↦ λp. λu. λq. Bottom;
    Eps ↦ λp. λu. λq. Equal (List a) u (Nil a);
    Sym i ↦
      match i {
        Take s ↦
          λp.
            λu.
              λq.
                match u {
                  Nil ↦ Bottom;
                  Cons x rest ↦
                    ‖ And (Equal Bool (has s x) True) (Equal (List a) rest (Nil a)) ‖
                };
        At e ↦
          λp.
            λu.
              λq. ‖ And (Equal Bool (edge_holds a word e p q) True) (Equal (List a) u (Nil a)) ‖
      };
    Alt l m ↦
      λp. λu. λq. ‖ Or (found_lang a c has word l p u q) (found_lang a c has word m p u q) ‖;
    Cat l m ↦
      λp. λu. λq. ‖ Joined a (found_lang a c has word l) (found_lang a c has word m) p u q ‖;
    Star l ↦ λp. λu. λq. ‖ Repeated a (found_lang a c has word l) p u q ‖
  }

pub data Occurrence
      (a : Type) (l : Option a → List a → Option a → Omega) (line : List a)
    : Type
    where {
  MkOccurrence :
    (before : List a)
    → (found : List a)
    → (after : List a)
    → Equal (List a) (list_append a before (list_append a found after)) line
    → l (previous_neighbour a (None a) before) found (next_neighbour a after (None a))
    → Occurrence a l line
}

export MkOccurrence
```

### Intervals and literal patterns

An interval stores a minimum and either a count of permitted extra pieces
or no upper bound. The expansion uses required concatenations, then
optional pieces or a final star. `IntervalPieces` counts the same list of
pieces used by `Repeated`; it does not read the expanded expression.

```ken
fn up_to (c : Type) (r : Regex (Item c)) (room : Nat) : Regex (Item c) =
  match room {
    Zero ↦ Eps (Item c);
    Suc rest ↦ Alt (Item c) (Eps (Item c)) (Cat (Item c) r (up_to c r rest))
  }

pub fn interval
      (c : Type) (r : Regex (Item c)) (lower : Nat) (extra : Option Nat)
    : Regex (Item c) =
  match lower {
    Zero ↦
      match extra {
        None ↦ Star (Item c) r;
        Some n ↦ up_to c r n
      };
    Suc m ↦ Cat (Item c) r (interval c r m extra)
  }

fn within (a : Type) (room : Nat) (ws : List (List a)) : Omega =
  match room {
    Zero ↦
      match ws {
        Nil ↦ Top;
        Cons _ _ ↦ Bottom
      };
    Suc n ↦
      match ws {
        Nil ↦ Top;
        Cons _ rest ↦ within a n rest
      }
  }

pub fn interval_count
      (a : Type) (lower : Nat) (extra : Option Nat) (ws : List (List a))
    : Omega =
  match lower {
    Zero ↦
      match extra {
        None ↦ Top;
        Some n ↦ within a n ws
      };
    Suc m ↦ next_count a (interval_count a m extra) ws
  }

pub data IntervalPieces
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (lower : Nat)
      (extra : Option Nat)
      (p : Option a)
      (u : List a)
      (q : Option a)
    : Type
    where {
  MkIntervalPieces :
    (ws : List (List a))
    → Equal (List a) (list_concat a ws) u
    → repeat_chain a l p ws q
    → interval_count a lower extra ws
    → IntervalPieces a l lower extra p u q
}

export MkIntervalPieces

fn literal_atom (b : UInt8) : Regex (Item ByteClass) =
  Sym (Item ByteClass) (Take ByteClass (Only b))

pub fn plain_expression (w : List UInt8) : Regex (Item ByteClass) =
  match w {
    Nil ↦ Eps (Item ByteClass);
    Cons b rest ↦ Cat (Item ByteClass) (literal_atom b) (plain_expression rest)
  }

fn byte_lang (r : Regex (Item ByteClass)) : Option UInt8 → List UInt8 → Option UInt8 → Omega =
  found_lang UInt8 ByteClass accepts_byte word_byte r

fn literal_equal (b : UInt8) (w : List UInt8) : Omega =
  Equal (List UInt8) w (Cons UInt8 b (Nil UInt8))

pub fn substring (p : List UInt8) (line : List UInt8) : Omega =
  ‖ Infix UInt8 (λw.Equal (List UInt8) w p) line ‖
```

### Parser and error text

The parser keeps the unfinished atom available for postfix operators. A
zero-width test written directly goes into the prefix instead, so the next
postfix sign starts a literal atom. A stack saves expressions across group
openings. The parser checks interval syntax and records the expansion cost
before emitting the expression. The
input-length fuel bounds the number of scanner steps, each of which
consumes at least one byte.

```ken
pub data BasicRegexError =
  UnmatchedGroup
  | UnmatchedGroupEnd
  | UnmatchedInterval
  | BadInterval
  | TooBig
  | UnmatchedBracket
  | BadClassName
  | BadRangeEnd
  | BadCollation
  | TrailingBackslash
  | BackReference
  | UnfinishedBracket

export UnmatchedGroup,
  UnmatchedGroupEnd,
  UnmatchedInterval,
  BadInterval,
  TooBig,
  UnmatchedBracket,
  BadClassName,
  BadRangeEnd,
  BadCollation,
  TrailingBackslash,
  BackReference,
  UnfinishedBracket

pub fn basic_regex_error_text (e : BasicRegexError) : Bytes =
  match e {
    UnmatchedGroup ↦ b"Unmatched ( or \\(";
    UnmatchedGroupEnd ↦ b"Unmatched ) or \\)";
    UnmatchedInterval ↦ b"Unmatched \\{";
    BadInterval ↦ b"Invalid content of \\{\\}";
    TooBig ↦ b"Regular expression too big";
    UnmatchedBracket ↦ b"Unmatched [, [^, [:, [., or [=";
    BadClassName ↦ b"Invalid character class name";
    BadRangeEnd ↦ b"Invalid range end";
    BadCollation ↦ b"Invalid collation character";
    TrailingBackslash ↦ b"Trailing backslash";
    BackReference ↦ b"Back-references are not supported";
    UnfinishedBracket ↦ b"Invalid regular expression"
  }

fn is_code (b : UInt8) (k : Int) : Bool = eq_int (uint8_to_int b) k

fn between (lo : Int) (hi : Int) (n : Int) : Bool = bool_and (leq_int lo n) (leq_int n hi)

fn starts (w : List UInt8) (k : Int) : Bool =
  match w {
    Nil ↦ False;
    Cons b _ ↦ is_code b k
  }

fn escaped_as (w : List UInt8) (k : Int) : Bool =
  match w {
    Cons b (Cons c _) ↦ bool_and (is_code b 92) (is_code c k);
    Nil ↦ False;
    Cons _ Nil ↦ False
  }

data Glyph = Plain | Caret | Dollar | Dot | Bracket | Slash | Asterisk

fn glyph (b : UInt8) : Glyph =
  match is_code b 94 {
    True ↦ Caret;
    False ↦
      match is_code b 36 {
        True ↦ Dollar;
        False ↦
          match is_code b 46 {
            True ↦ Dot;
            False ↦
              match is_code b 91 {
                True ↦ Bracket;
                False ↦
                  match is_code b 92 {
                    True ↦ Slash;
                    False ↦
                      match is_code b 42 {
                        True ↦ Asterisk;
                        False ↦ Plain
                      }
                  }
              }
          }
      }
  }

pub fn plain_pattern (w : List UInt8) : Bool =
  match w {
    Nil ↦ True;
    Cons b rest ↦
      match glyph b {
        Plain ↦ plain_pattern rest;
        Caret ↦ False;
        Dollar ↦ False;
        Dot ↦ False;
        Bracket ↦ False;
        Slash ↦ False;
        Asterisk ↦ False
      }
  }

fn range (lo : Int) (hi : Int) : Pair UInt8 UInt8 = (int_to_uint8_raw lo, int_to_uint8_raw hi)

const word_ranges : List (Pair UInt8 UInt8) =
  (Cons (Pair UInt8 UInt8) (range 48 57)
  (Cons (Pair UInt8 UInt8) (range 65 90)
  (Cons (Pair UInt8 UInt8) (range 95 95)
  (Cons (Pair UInt8 UInt8) (range 97 122)
  (Nil (Pair UInt8 UInt8))))))

const space_ranges : List (Pair UInt8 UInt8) =
  (Cons (Pair UInt8 UInt8) (range 9 13)
  (Cons (Pair UInt8 UInt8) (range 32 32)
  (Nil (Pair UInt8 UInt8))))

fn class_named (name : List UInt8) (key : Bytes) : Bool =
  list_eq UInt8 uint8_deceq_eq name (bytes_to_list key)

fn class_ranges (name : List UInt8) : Option (List (Pair UInt8 UInt8)) =
  let t : Type =
    List (Pair UInt8 UInt8)
  in
    match class_named name b"alnum" {
      True ↦
        Some
          t
          (Cons (Pair UInt8 UInt8) (range 48 57)
          (Cons (Pair UInt8 UInt8) (range 65 90)
          (Cons (Pair UInt8 UInt8) (range 97 122)
          (Nil (Pair UInt8 UInt8)))));
      False ↦
        match class_named name b"alpha" {
          True ↦
            Some
              t
              (Cons (Pair UInt8 UInt8) (range 65 90)
              (Cons (Pair UInt8 UInt8) (range 97 122)
              (Nil (Pair UInt8 UInt8))));
          False ↦
            match class_named name b"blank" {
              True ↦
                Some
                  t
                  (Cons (Pair UInt8 UInt8) (range 9 9)
                  (Cons (Pair UInt8 UInt8) (range 32 32)
                  (Nil (Pair UInt8 UInt8))));
              False ↦
                match class_named name b"cntrl" {
                  True ↦
                    Some
                      t
                      (Cons (Pair UInt8 UInt8) (range 0 31)
                      (Cons (Pair UInt8 UInt8) (range 127 127)
                      (Nil (Pair UInt8 UInt8))));
                  False ↦
                    match class_named name b"digit" {
                      True ↦
                        Some t (Cons (Pair UInt8 UInt8) (range 48 57) (Nil (Pair UInt8 UInt8)));
                      False ↦
                        match class_named name b"graph" {
                          True ↦
                            Some
                              t
                              (Cons (Pair UInt8 UInt8) (range 33 126) (Nil (Pair UInt8 UInt8)));
                          False ↦
                            match class_named name b"lower" {
                              True ↦
                                Some
                                  t
                                  (Cons
                                    (Pair UInt8 UInt8)
                                    (range 97 122)
                                    (Nil (Pair UInt8 UInt8)));
                              False ↦
                                match class_named name b"print" {
                                  True ↦
                                    Some
                                      t
                                      (Cons
                                        (Pair UInt8 UInt8)
                                        (range 32 126)
                                        (Nil (Pair UInt8 UInt8)));
                                  False ↦
                                    match class_named name b"punct" {
                                      True ↦
                                        Some
                                          t
                                          (Cons (Pair UInt8 UInt8) (range 33 47)
                                          (Cons (Pair UInt8 UInt8) (range 58 64)
                                          (Cons (Pair UInt8 UInt8) (range 91 96)
                                          (Cons (Pair UInt8 UInt8) (range 123 126)
                                          (Nil (Pair UInt8 UInt8))))));
                                      False ↦
                                        match class_named name b"space" {
                                          True ↦ Some t space_ranges;
                                          False ↦
                                            match class_named name b"upper" {
                                              True ↦
                                                Some
                                                  t
                                                  (Cons
                                                    (Pair UInt8 UInt8)
                                                    (range 65 90)
                                                    (Nil (Pair UInt8 UInt8)));
                                              False ↦
                                                match class_named name b"xdigit" {
                                                  True ↦
                                                    Some
                                                      t
                                                      (Cons (Pair UInt8 UInt8) (range 48 57)
                                                      (Cons (Pair UInt8 UInt8) (range 65 70)
                                                      (Cons (Pair UInt8 UInt8) (range 97 102)
                                                      (Nil (Pair UInt8 UInt8)))));
                                                  False ↦ None t
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

data Cut = NoCut | CutAt (List UInt8) (List UInt8)

fn cut_prepend (b : UInt8) (rest : Cut) : Cut =
  match rest {
    NoCut ↦ NoCut;
    CutAt left right ↦ CutAt (Cons UInt8 b left) right
  }

fn bracket_key (mark : UInt8) (xs : List UInt8) : Cut =
  match xs {
    Nil ↦ NoCut;
    Cons b rest ↦
      match bool_and (uint8_deceq_eq mark b) (starts rest 93) {
        True ↦
          match rest {
            Nil ↦ NoCut;
            Cons _ tail ↦ CutAt (Nil UInt8) tail
          };
        False ↦ cut_prepend b (bracket_key mark rest)
      }
  }

data SetPart = EndByte UInt8 | SetRanges (List (Pair UInt8 UInt8))

data SetRead = SetError BasicRegexError | SetReadAt SetPart (List UInt8)

fn finish_key (mark : UInt8) (cut : Cut) : SetRead =
  match cut {
    NoCut ↦ SetError UnmatchedBracket;
    CutAt name tail ↦
      match is_code mark 58 {
        True ↦
          match class_ranges name {
            None ↦ SetError BadClassName;
            Some rs ↦ SetReadAt (SetRanges rs) tail
          };
        False ↦
          match name {
            Cons b Nil ↦
              match is_code mark 46 {
                True ↦ SetReadAt (EndByte b) tail;
                False ↦
                  SetReadAt
                    (SetRanges (Cons (Pair UInt8 UInt8) (b, b) (Nil (Pair UInt8 UInt8))))
                    tail
              };
            Nil ↦ SetError BadCollation;
            Cons _ (Cons _ _) ↦ SetError BadCollation
          }
      }
  }

fn read_set_part (xs : List UInt8) : SetRead =
  match xs {
    Nil ↦ SetError UnmatchedBracket;
    Cons x rest ↦
      match rest {
        Nil ↦ SetReadAt (EndByte x) rest;
        Cons mark tail ↦
          match bool_and
            (is_code x 91)
            (bool_or (is_code mark 58) (bool_or (is_code mark 46) (is_code mark 61))) {
            True ↦ finish_key mark (bracket_key mark tail);
            False ↦ SetReadAt (EndByte x) rest
          }
      }
  }

fn add_part (part : SetPart) (rs : List (Pair UInt8 UInt8)) : List (Pair UInt8 UInt8) =
  match part {
    EndByte b ↦ Cons (Pair UInt8 UInt8) (b, b) rs;
    SetRanges add_rs ↦ list_append (Pair UInt8 UInt8) add_rs rs
  }

data BracketRead = BracketError BasicRegexError | BracketReadAt ByteClass (List UInt8)

fn real_dash (xs : List UInt8) : Bool =
  match xs {
    Cons b (Cons c _) ↦ bool_and (is_code b 45) (bool_not (is_code c 93));
    Nil ↦ False;
    Cons _ Nil ↦ False
  }

fn bracket_rest
      (fuel : Nat) (neg : Bool) (xs : List UInt8) (rs : List (Pair UInt8 UInt8)) (first : Bool)
    : BracketRead =
  match fuel {
    Zero ↦ BracketError UnmatchedBracket;
    Suc k ↦
      match xs {
        Nil ↦ BracketError UnmatchedBracket;
        Cons b tail ↦
          match bool_and (bool_not first) (is_code b 93) {
            True ↦ BracketReadAt (OneOf neg rs) tail;
            False ↦
              match read_set_part xs {
                SetError e ↦ BracketError e;
                SetReadAt part after ↦
                  match bool_not (real_dash after) {
                    True ↦ bracket_rest k neg after (add_part part rs) False;
                    False ↦
                      match part {
                        SetRanges _ ↦ BracketError BadRangeEnd;
                        EndByte lo ↦
                          match after {
                            Nil ↦ BracketError UnmatchedBracket;
                            Cons _ rhs ↦
                              match read_set_part rhs {
                                SetError e ↦ BracketError e;
                                SetReadAt (SetRanges _) _ ↦ BracketError BadRangeEnd;
                                SetReadAt (EndByte hi) right ↦
                                  match real_dash right {
                                    True ↦ BracketError BadRangeEnd;
                                    False ↦
                                      bracket_rest
                                        k
                                        neg
                                        right
                                        (Cons (Pair UInt8 UInt8) (lo, hi) rs)
                                        False
                                  }
                              }
                          }
                      }
                  }
              }
          }
      }
  }

fn read_bracket (fuel : Nat) (xs : List UInt8) : BracketRead =
  match xs {
    Nil ↦ BracketError UnfinishedBracket;
    Cons b tail ↦
      match is_code b 94 {
        True ↦
          match tail {
            Nil ↦ BracketError UnfinishedBracket;
            Cons _ _ ↦ bracket_rest fuel True tail (Nil (Pair UInt8 UInt8)) True
          };
        False ↦ bracket_rest fuel False xs (Nil (Pair UInt8 UInt8)) True
      }
  }

fn interval_cut (xs : List UInt8) : Cut =
  match xs {
    Nil ↦ NoCut;
    Cons b rest ↦
      match is_code b 92 {
        True ↦
          match rest {
            Nil ↦ NoCut;
            Cons c tail ↦
              match is_code c 125 {
                True ↦ CutAt (Nil UInt8) tail;
                False ↦ cut_prepend b (cut_prepend c (interval_cut tail))
              }
          };
        False ↦ cut_prepend b (interval_cut rest)
      }
  }

data BreDecimal = DecimalEnd Bool Int (List UInt8)

fn decimal (xs : List UInt8) (seen : Bool) (n : Int) : BreDecimal =
  match xs {
    Nil ↦ DecimalEnd seen n (Nil UInt8);
    Cons b tail ↦
      let code : Int =
        uint8_to_int b
      in
        match between 48 57 code {
          False ↦ DecimalEnd seen n xs;
          True ↦
            decimal
              tail
              True
              (match leq_int 256 n {
                True ↦ 256;
                False ↦ add_int (mul_int n 10) (sub_int code 48)
              })
        }
  }

data Bounds = BadBounds | BoundsAt Int (Option Int)

fn read_bounds (xs : List UInt8) : Bounds =
  match decimal xs False 0 {
    DecimalEnd has_lo lo rest ↦
      match rest {
        Nil ↦
          match has_lo {
            True ↦ BoundsAt lo (Some Int lo);
            False ↦ BadBounds
          };
        Cons sep tail ↦
          match is_code sep 44 {
            False ↦ BadBounds;
            True ↦
              match decimal tail False 0 {
                DecimalEnd has_hi hi Nil ↦
                  match has_hi {
                    False ↦ BoundsAt lo (None Int);
                    True ↦ BoundsAt lo (Some Int hi)
                  };
                DecimalEnd _ _ (Cons _ _) ↦ BadBounds
              }
          }
      }
  }

data Build =
  EmptyBuild
  | ByteBuild ByteClass
  | EdgeBuild Edge
  | JoinBuild Build Build
  | ChoiceBuild Build Build
  | RepeatBuild Build Int (Option Int)

data Piece = PieceOf Build Int

data Frame = FrameOf (Option Piece) Piece (Option Piece) Bool

data ParseStep = NextStep Frame (List Frame) (List UInt8) | StopStep BasicRegexError

const empty_piece : Piece = PieceOf EmptyBuild 0

const initial_frame : Frame = FrameOf (None Piece) empty_piece (None Piece) True

fn join_piece (l : Piece) (r : Piece) : Piece =
  match l {
    PieceOf EmptyBuild _ ↦ r;
    PieceOf left a ↦
      match r {
        PieceOf EmptyBuild _ ↦ l;
        PieceOf right b ↦ PieceOf (JoinBuild left right) (add_int a b)
      }
  }

fn choice_piece (l : Piece) (r : Piece) : Piece =
  match l {
    PieceOf left a ↦
      match r {
        PieceOf right b ↦
          match eq_int (add_int a b) 0 {
            True ↦ empty_piece;
            False ↦ PieceOf (ChoiceBuild left right) (add_int a b)
          }
      }
  }

fn flush_piece (prefix : Piece) (last_piece : Option Piece) : Piece =
  match last_piece {
    None ↦ prefix;
    Some p ↦ join_piece prefix p
  }

fn finish_frame (fr : Frame) : Piece =
  match fr {
    FrameOf alts prefix pending _ ↦
      match alts {
        None ↦ flush_piece prefix pending;
        Some l ↦ choice_piece l (flush_piece prefix pending)
      }
  }

fn begin_alternative (f : Frame) : Frame =
  FrameOf (Some Piece (finish_frame f)) empty_piece (None Piece) True

fn push_piece (p : Piece) (fr : Frame) : Frame =
  match fr {
    FrameOf alts prefix pending _ ↦
      FrameOf alts (flush_piece prefix pending) (Some Piece p) False
  }

fn push_edge (e : Edge) (fr : Frame) : Frame =
  match fr {
    FrameOf alts prefix pending _ ↦
      FrameOf
        alts
        (join_piece (flush_piece prefix pending) (PieceOf (EdgeBuild e) 1))
        (None Piece)
        False
  }

fn emit_byte
      (cls : ByteClass) (f : Frame) (stack : List Frame) (tail : List UInt8)
    : ParseStep =
  NextStep (push_piece (PieceOf (ByteBuild cls) 1) f) stack tail

fn emit_edge (e : Edge) (f : Frame) (stack : List Frame) (tail : List UInt8) : ParseStep =
  NextStep (push_edge e f) stack tail

fn bracket_step (fuel : Nat) (f : Frame) (stack : List Frame) (tail : List UInt8) : ParseStep =
  match read_bracket fuel tail {
    BracketError e ↦ StopStep e;
    BracketReadAt cls rest ↦ emit_byte cls f stack rest
  }

fn interval_repeat
      (lo : Int)
      (extra : Option Int)
      (p : Piece)
      (alts : Option Piece)
      (prefix : Piece)
      (stack : List Frame)
      (tail : List UInt8)
    : ParseStep =
  match p {
    PieceOf b n ↦
      let
        copies_n : Int =
          match extra {
            None ↦ add_int lo 1;
            Some k ↦ add_int lo k
          };
        weight : Int = mul_int copies_n n
      in
        match leq_int weight 4096 {
          False ↦ StopStep TooBig;
          True ↦
            let next_piece : Piece =
              match eq_int weight 0 {
                True ↦ empty_piece;
                False ↦ PieceOf (RepeatBuild b lo extra) weight
              }
            in
              NextStep (FrameOf alts prefix (Some Piece next_piece) False) stack tail
        }
  }

fn finish_bounds
      (lo : Int)
      (hi : Option Int)
      (p : Piece)
      (alts : Option Piece)
      (prefix : Piece)
      (stack : List Frame)
      (tail : List UInt8)
    : ParseStep =
  match leq_int lo 255 {
    False ↦ StopStep TooBig;
    True ↦
      match hi {
        None ↦ interval_repeat lo (None Int) p alts prefix stack tail;
        Some high ↦
          match leq_int high 255 {
            False ↦ StopStep TooBig;
            True ↦
              match leq_int lo high {
                False ↦ StopStep BadInterval;
                True ↦ interval_repeat lo (Some Int (sub_int high lo)) p alts prefix stack tail
              }
          }
      }
  }

fn read_interval
      (p : Piece) (alts : Option Piece) (prefix : Piece) (stack : List Frame) (xs : List UInt8)
    : ParseStep =
  match interval_cut xs {
    NoCut ↦ StopStep UnmatchedInterval;
    CutAt content tail ↦
      match read_bounds content {
        BadBounds ↦ StopStep BadInterval;
        BoundsAt lo hi ↦ finish_bounds lo hi p alts prefix stack tail
      }
  }

data Quantifier = TimesAny | TimesSome | TimesMaybe | TimesInterval

fn quantify
      (q : Quantifier) (as_byte : UInt8) (fr : Frame) (stack : List Frame) (tail : List UInt8)
    : ParseStep =
  match fr {
    FrameOf alts prefix pending _ ↦
      match pending {
        None ↦ emit_byte (Only as_byte) fr stack tail;
        Some p ↦
          match q {
            TimesAny ↦ interval_repeat 0 (None Int) p alts prefix stack tail;
            TimesSome ↦ interval_repeat 1 (None Int) p alts prefix stack tail;
            TimesMaybe ↦ interval_repeat 0 (Some Int 1) p alts prefix stack tail;
            TimesInterval ↦ read_interval p alts prefix stack tail
          }
      }
  }

data EscapeGlyph =
  OpenGroup
  | CloseGroup
  | Branch
  | Plus
  | Maybe
  | Brace
  | BeginLine
  | EndLine
  | EscEdge Edge
  | EscClass ByteClass
  | ReferBack
  | EscPlain

fn escape_glyph (code : Int) : EscapeGlyph =
  match eq_int code 40 {
    True ↦ OpenGroup;
    False ↦
      match eq_int code 41 {
        True ↦ CloseGroup;
        False ↦
          match eq_int code 124 {
            True ↦ Branch;
            False ↦
              match eq_int code 43 {
                True ↦ Plus;
                False ↦
                  match eq_int code 63 {
                    True ↦ Maybe;
                    False ↦
                      match eq_int code 123 {
                        True ↦ Brace;
                        False ↦
                          match eq_int code 96 {
                            True ↦ BeginLine;
                            False ↦
                              match eq_int code 39 {
                                True ↦ EndLine;
                                False ↦
                                  match eq_int code 60 {
                                    True ↦ EscEdge WordStart;
                                    False ↦
                                      match eq_int code 62 {
                                        True ↦ EscEdge WordEnd;
                                        False ↦
                                          match eq_int code 98 {
                                            True ↦ EscEdge WordEdge;
                                            False ↦
                                              match eq_int code 66 {
                                                True ↦ EscEdge NotWordEdge;
                                                False ↦
                                                  match eq_int code 119 {
                                                    True ↦ EscClass (OneOf False word_ranges);
                                                    False ↦
                                                      match eq_int code 87 {
                                                        True ↦
                                                          EscClass (OneOf True word_ranges);
                                                        False ↦
                                                          match eq_int code 115 {
                                                            True ↦
                                                              EscClass
                                                                (OneOf False space_ranges);
                                                            False ↦
                                                              match eq_int code 83 {
                                                                True ↦
                                                                  EscClass
                                                                    (OneOf True space_ranges);
                                                                False ↦
                                                                  match between 49 57 code {
                                                                    True ↦ ReferBack;
                                                                    False ↦ EscPlain
                                                                  }
                                                              }
                                                          }
                                                      }
                                                  }
                                              }
                                          }
                                      }
                                  }
                              }
                          }
                      }
                  }
              }
          }
      }
  }

fn at_start (f : Frame) : Bool =
  match f {
    FrameOf _ _ _ b ↦ b
  }

fn escaped_step (b : UInt8) (tail : List UInt8) (f : Frame) (stack : List Frame) : ParseStep =
  match escape_glyph (uint8_to_int b) {
    OpenGroup ↦ NextStep initial_frame (Cons Frame f stack) tail;
    CloseGroup ↦
      match stack {
        Nil ↦ StopStep UnmatchedGroupEnd;
        Cons outer rest ↦ NextStep (push_piece (finish_frame f) outer) rest tail
      };
    Branch ↦ NextStep (begin_alternative f) stack tail;
    Plus ↦ quantify TimesSome b f stack tail;
    Maybe ↦ quantify TimesMaybe b f stack tail;
    Brace ↦ quantify TimesInterval b f stack tail;
    BeginLine ↦ emit_edge LineStart f stack tail;
    EndLine ↦ emit_edge LineEnd f stack tail;
    EscEdge e ↦ emit_edge e f stack tail;
    EscClass s ↦ emit_byte s f stack tail;
    ReferBack ↦ StopStep BackReference;
    EscPlain ↦ emit_byte (Only b) f stack tail
  }

fn at_end (w : List UInt8) : Bool =
  match w {
    Nil ↦ True;
    Cons _ _ ↦ bool_or (escaped_as w 41) (escaped_as w 124)
  }

const dot_class : ByteClass =
  OneOf True (Cons (Pair UInt8 UInt8) (range 0 0) (Nil (Pair UInt8 UInt8)))

fn step_parse
      (fuel : Nat) (b : UInt8) (xs : List UInt8) (f : Frame) (stack : List Frame)
    : ParseStep =
  match glyph b {
    Plain ↦ emit_byte (Only b) f stack xs;
    Caret ↦
      match at_start f {
        True ↦ emit_edge LineStart f stack xs;
        False ↦ emit_byte (Only b) f stack xs
      };
    Dollar ↦
      match at_end xs {
        True ↦ emit_edge LineEnd f stack xs;
        False ↦ emit_byte (Only b) f stack xs
      };
    Dot ↦ emit_byte dot_class f stack xs;
    Bracket ↦ bracket_step fuel f stack xs;
    Slash ↦
      match xs {
        Nil ↦ StopStep TrailingBackslash;
        Cons x tail ↦ escaped_step x tail f stack
      };
    Asterisk ↦ quantify TimesAny b f stack xs
  }

data ParsedBuild = Parsed Piece | ParseError BasicRegexError

fn parse_from (fuel : Nat) (w : List UInt8) (f : Frame) (stack : List Frame) : ParsedBuild =
  match w {
    Nil ↦
      match stack {
        Nil ↦ Parsed (finish_frame f);
        Cons _ _ ↦ ParseError UnmatchedGroup
      };
    Cons b xs ↦
      match fuel {
        Zero ↦ ParseError TooBig;
        Suc k ↦
          match step_parse k b xs f stack {
            StopStep e ↦ ParseError e;
            NextStep f2 s2 next_bytes ↦ parse_from k next_bytes f2 s2
          }
      }
  }

fn small_nat (fuel : Nat) (i : Int) : Nat =
  match fuel {
    Zero ↦ Zero;
    Suc n ↦
      match leq_int i 0 {
        True ↦ Zero;
        False ↦ Suc (small_nat n (sub_int i 1))
      }
  }

const byte_bound : Nat =
  mul
    (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc
    Zero))))))))))))))))
    (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc
    Zero))))))))))))))))

fn emit_build (b : Build) : Regex (Item ByteClass) =
  match b {
    EmptyBuild ↦ Eps (Item ByteClass);
    ByteBuild cls ↦ Sym (Item ByteClass) (Take ByteClass cls);
    EdgeBuild e ↦ Sym (Item ByteClass) (At ByteClass e);
    JoinBuild l r ↦ Cat (Item ByteClass) (emit_build l) (emit_build r);
    ChoiceBuild l r ↦ Alt (Item ByteClass) (emit_build l) (emit_build r);
    RepeatBuild b0 lo extra ↦
      interval
        ByteClass
        (emit_build b0)
        (small_nat byte_bound lo)
        (match extra {
          None ↦ None Nat;
          Some n ↦ Some Nat (small_nat byte_bound n)
        })
  }

fn parse_plan (w : List UInt8) : Result BasicRegexError (Regex (Item ByteClass)) =
  match parse_from (length UInt8 w) w initial_frame (Nil Frame) {
    ParseError e ↦ Err BasicRegexError (Regex (Item ByteClass)) e;
    Parsed (PieceOf plan _) ↦ Ok BasicRegexError (Regex (Item ByteClass)) (emit_build plan)
  }

fn parse_by (w : List UInt8) (plain : Bool) : Result BasicRegexError (Regex (Item ByteClass)) =
  match plain {
    True ↦ Ok BasicRegexError (Regex (Item ByteClass)) (plain_expression w);
    False ↦ parse_plan w
  }
```

### Adapting the line to the matcher

The translation uses a consuming cell for each byte and gap cells naming
their neighbours. A gap gets two copies per edge test that can hold there;
multiple consecutive tests may need the same position. With word edges,
atoms may skip gap cells; for anchors alone there are no inner gap cells.
Span selection uses the same cells and the matcher's longest-prefix
observer. Starting at the first gap cell of a byte boundary, it can skip
leading gaps without skipping a byte. After a Boolean hit it tries byte
boundaries in order, keeping the original neighbours at each boundary;
only consuming cells count toward the returned length.

```ken
fn search_line
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (line : List a)
    : Bool =
  let es : List Edge =
    edges c r
  in
    regex_search
      (Cell a)
      (Probe c)
      (probe a c has word)
      (compiled c (any_inner es) r)
      (cells a (copies a word es) (None a) line)

pub data RegexMatchSpan = ByteSpan Nat Nat

export ByteSpan

pub data SpanAt
      (a : Type) (l : Option a → List a → Option a → Omega) (line : List a) (s : Nat) (n : Nat)
    : Type
    where {
  MkSpanAt :
    (before : List a)
    → (found : List a)
    → (after : List a)
    → Equal (List a) (list_append a before (list_append a found after)) line
    → Equal Nat (length a before) s
    → Equal Nat (length a found) n
    → l (previous_neighbour a (None a) before) found (next_neighbour a after (None a))
    → SpanAt a l line s n
}

export MkSpanAt

pub fn span_lang (r : Regex (Item ByteClass)) (line : List UInt8) (s : Nat) (n : Nat) : Omega =
  ‖ SpanAt UInt8 (found_lang UInt8 ByteClass accepts_byte word_byte r) line s n ‖

pub fn at_line_start (r : Regex (Item ByteClass)) : Regex (Item ByteClass) =
  Cat (Item ByteClass) (Sym (Item ByteClass) (At ByteClass LineStart)) r

pub fn basic_regex_match_span
      (r : Regex (Item ByteClass)) (line : List UInt8)
    : Option RegexMatchSpan =
  match basic_regex_search r line {
    False ↦ None RegexMatchSpan;
    True ↦ first_span UInt8 ByteClass accepts_byte word_byte r (None UInt8) line Zero
  }

fn first_span
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (p : Option a)
      (rest : List a)
      (at : Nat)
    : Option RegexMatchSpan =
  match longest_here a c has word r p rest {
    Some n ↦ Some RegexMatchSpan (ByteSpan at n);
    None ↦
      match rest {
        Nil ↦ None RegexMatchSpan;
        Cons x more ↦ first_span a c has word r (Some a x) more (Suc at)
      }
  }

fn longest_here
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (p : Option a)
      (rest : List a)
    : Option Nat =
  let
    es : List Edge = edges c r;
    line_cells : List (Cell a) = cells a (copies a word es) p rest
  in
    match regex_longest_prefix
      (Cell a)
      (Probe c)
      (probe a c has word)
      (Cat (Probe c) (Star (Probe c) (Sym (Probe c) (AnyGap c))) (compiled c (any_inner es) r))
      line_cells {
      None ↦ None Nat;
      Some k ↦ Some Nat (puts a k line_cells)
    }

fn puts (a : Type) (k : Nat) (u : List (Cell a)) : Nat =
  match k {
    Zero ↦ Zero;
    Suc j ↦
      match u {
        Nil ↦ Zero;
        Cons z r ↦
          match z {
            Gap _ _ ↦ puts a j r;
            Put _ ↦ Suc (puts a j r)
          }
      }
  }

pub fn basic_regex_has_group (pattern : List UInt8) : Bool =
  opens_group (length UInt8 pattern) pattern initial_frame

fn opens_group (fuel : Nat) (w : List UInt8) (f : Frame) : Bool =
  match w {
    Nil ↦ False;
    Cons b xs ↦
      match fuel {
        Zero ↦ False;
        Suc k ↦
          match step_parse k b xs f (Nil Frame) {
            StopStep _ ↦ False;
            NextStep f2 stack rest ↦
              match stack {
                Cons _ _ ↦ True;
                Nil ↦ opens_group k rest f2
              }
          }
      }
  }

data Cell a = Gap (Option a) (Option a) | Put a

data Probe c = AnyGap | Look Edge | Eat c

fn probe
      (a : Type) (c : Type) (has : c → a → Bool) (word : a → Bool) (b : Probe c) (x : Cell a)
    : Bool =
  match b {
    AnyGap ↦
      match x {
        Gap _ _ ↦ True;
        Put _ ↦ False
      };
    Look e ↦
      match x {
        Gap p q ↦ edge_holds a word e p q;
        Put _ ↦ False
      };
    Eat s ↦
      match x {
        Gap _ _ ↦ False;
        Put y ↦ has s y
      }
  }

fn edges (c : Type) (r : Regex (Item c)) : List Edge =
  match r {
    Fail ↦ Nil Edge;
    Eps ↦ Nil Edge;
    Sym i ↦
      match i {
        Take _ ↦ Nil Edge;
        At e ↦ Cons Edge e (Nil Edge)
      };
    Alt l m ↦ list_append Edge (edges c l) (edges c m);
    Cat l m ↦ list_append Edge (edges c l) (edges c m);
    Star l ↦ edges c l
  }

fn inner (e : Edge) : Bool =
  match e {
    LineStart ↦ False;
    LineEnd ↦ False;
    WordStart ↦ True;
    WordEnd ↦ True;
    WordEdge ↦ True;
    NotWordEdge ↦ True
  }

fn any_inner (es : List Edge) : Bool =
  match es {
    Nil ↦ False;
    Cons e r ↦ bool_or (inner e) (any_inner r)
  }

fn tally (b : Bool) (n : Nat) : Nat =
  match b {
    True ↦ Suc n;
    False ↦ n
  }

fn need (a : Type) (word : a → Bool) (es : List Edge) (p : Option a) (q : Option a) : Nat =
  match es {
    Nil ↦ Zero;
    Cons e r ↦ tally (edge_holds a word e p q) (need a word r p q)
  }

fn double (n : Nat) : Nat = add n n

fn copies (a : Type) (word : a → Bool) (es : List Edge) (p : Option a) (q : Option a) : Nat =
  double (need a word es p q)

fn rep (t : Type) (n : Nat) (x : t) : List t =
  match n {
    Zero ↦ Nil t;
    Suc m ↦ Cons t x (rep t m x)
  }

fn gaps (a : Type) (n : Nat) (p : Option a) (q : Option a) : List (Cell a) =
  rep (Cell a) n (Gap a p q)

fn cells
      (a : Type) (m : Option a → Option a → Nat) (p : Option a) (w : List a)
    : List (Cell a) =
  match w {
    Nil ↦ gaps a (m p (None a)) p (None a);
    Cons x r ↦
      list_append
        (Cell a)
        (gaps a (m p (Some a x)) p (Some a x))
        (Cons (Cell a) (Put a x) (cells a m (Some a x) r))
  }

fn atom (c : Type) (f : Bool) (b : Probe c) : Regex (Probe c) =
  match f {
    True ↦ Cat (Probe c) (Star (Probe c) (Sym (Probe c) (AnyGap c))) (Sym (Probe c) b);
    False ↦ Sym (Probe c) b
  }

fn compiled (c : Type) (f : Bool) (r : Regex (Item c)) : Regex (Probe c) =
  match r {
    Fail ↦ Fail (Probe c);
    Eps ↦ Eps (Probe c);
    Sym i ↦
      match i {
        Take s ↦ atom c f (Eat c s);
        At e ↦ atom c f (Look c e)
      };
    Alt l m ↦ Alt (Probe c) (compiled c f l) (compiled c f m);
    Cat l m ↦ Cat (Probe c) (compiled c f l) (compiled c f m);
    Star l ↦ Star (Probe c) (compiled c f l)
  }
```

## 3. Using it

```ken ignore
match basic_regex (bytes_to_list b"^ab[0-9]$") {
  Err reason ↦ basic_regex_error_text reason;
  Ok expression ↦ match basic_regex_search expression (bytes_to_list b"ab7") {
    True ↦ b"found";
    False ↦ b"not found"
  }
}
```

A consumer keeps `Err` separate from a successful parse that does not match.
`basic_regex_match_span` also distinguishes a miss from a match of length
zero. Compose with `at_line_start` to restrict the entire expression to the
start of the line. Capture text is not returned; a client that refuses a
real group checks `basic_regex_has_group` only after a successful parse.

## 4. Laws & proofs

The twelve public laws in [§98.5][completion-laws] connect the decisions to
independent witnesses. Search is equivalent to `Occurrence`. A plain
pattern parses as its literal expression and search is equivalent to
byte-wise substring membership. An interval's language is that of its
counted pieces between the same neighbours. A span witnesses a match at
the earliest start and longest length there; anchoring retains exactly
those matches whose start is zero.

[completion-laws]: ../../../../spec/50-stdlib/98-basic-regex.md#5-completion-laws

### Search soundness

Erasing cells gives the original bytes. The gap-position invariant and the
matcher soundness law turn a matching cell span into a byte occurrence.

```ken
fn lang
      (a : Type) (c : Type) (has : c → a → Bool) (word : a → Bool) (r : Regex (Probe c))
    : List (Cell a) → Omega =
  regex_lang (Cell a) (Probe c) (probe a c has word) r

theorem carry (t : Type) (p : t → Omega) (s : t) (u : t) (e : Equal t s u) (ps : p s) : p u =
  J (λu2 _. p u2) ps e

theorem use_and (p : Omega) (q : Omega) (g : Omega) : (‖ And p q ‖) → (p → q → g) → g =
  λh.
    λf.
      elim_trunc
        g
        (λb.
          match b {
            Both hp hq ↦ f hp hq
          })
        h

theorem use_or (p : Omega) (q : Omega) (g : Omega) : (‖ Or p q ‖) → (p → g) → (q → g) → g =
  λh.
    λf.
      λk.
        elim_trunc
          g
          (λo.
            match o {
              Inl hp ↦ f hp;
              Inr hq ↦ k hq
            })
          h

theorem both (p : Omega) (q : Omega) : p → q → (‖ And p q ‖) =
  λh. λk. trunc_intro (Both p q h k)

fn bytes (a : Type) (u : List (Cell a)) : List a =
  match u {
    Nil ↦ Nil a;
    Cons z r ↦
      match z {
        Gap _ _ ↦ bytes a r;
        Put x ↦ Cons a x (bytes a r)
      }
  }

-- Every gap in the cells names its own two neighbours.
fn fair (a : Type) (p : Option a) (u : List (Cell a)) (q : Option a) : Omega =
  match u {
    Nil ↦ Equal Bool True True;
    Cons z r ↦
      match z {
        Gap p2 q2 ↦
          ‖ And
            (‖ And
              (Equal (Option a) p2 p)
              (Equal (Option a) q2 (next_neighbour a (bytes a r) q)) ‖)
            (fair a p r q) ‖;
        Put x ↦ fair a (Some a x) r q
      }
  }

theorem bytes_append
      (a : Type) (u : List (Cell a)) (v : List (Cell a))
    : Equal
        (List a)
        (bytes a (list_append (Cell a) u v))
        (list_append a (bytes a u) (bytes a v)) =
  match u {
    Nil ↦ Refl;
    Cons z r ↦
      match z {
        Gap p q ↦ bytes_append a r v;
        Put x ↦
          cong
            (List a)
            (List a)
            (bytes a (list_append (Cell a) r v))
            (list_append a (bytes a r) (bytes a v))
            (λt. Cons a x t)
            (bytes_append a r v)
      }
  }

theorem next_append
      (a : Type) (u : List a) (v : List a) (q : Option a)
    : Equal
        (Option a)
        (next_neighbour a (list_append a u v) q)
        (next_neighbour a u (next_neighbour a v q)) =
  match u {
    Nil ↦ Refl;
    Cons x r ↦ Refl
  }

theorem last_append
      (a : Type) (u : List a)
    : (p : Option a)
      → (v : List a)
      → Equal
        (Option a)
        (previous_neighbour a p (list_append a u v))
        (previous_neighbour a (previous_neighbour a p u) v) =
  match u {
    Nil ↦ λp. λv. Refl;
    Cons x r ↦ λp. λv. last_append a r (Some a x) v
  }

theorem fair_split
      (a : Type) (u : List (Cell a))
    : (v : List (Cell a))
      → (p : Option a)
      → (q : Option a)
      → fair a p (list_append (Cell a) u v) q
      → (‖ And
          (fair a p u (next_neighbour a (bytes a v) q))
          (fair a (previous_neighbour a p (bytes a u)) v q) ‖) =
  match u {
    Nil ↦ λv. λp. λq. λh. both (Equal Bool True True) (fair a p v q) Proved h;
    Cons z r ↦
      match z {
        Put x ↦ λv. λp. λq. λh. fair_split a r v (Some a x) q h;
        Gap p2 q2 ↦
          λv.
            λp.
              λq.
                λh.
                  use_and
                    (‖ And
                      (Equal (Option a) p2 p)
                      (Equal
                        (Option a)
                        q2
                        (next_neighbour a (bytes a (list_append (Cell a) r v)) q)) ‖)
                    (fair a p (list_append (Cell a) r v) q)
                    (‖ And
                      (fair
                        a
                        p
                        (Cons (Cell a) (Gap a p2 q2) r)
                        (next_neighbour a (bytes a v) q))
                      (fair a (previous_neighbour a p (bytes a r)) v q) ‖)
                    h
                    (λk.
                      λrest.
                        use_and
                          (fair a p r (next_neighbour a (bytes a v) q))
                          (fair a (previous_neighbour a p (bytes a r)) v q)
                          (‖ And
                            (fair
                              a
                              p
                              (Cons (Cell a) (Gap a p2 q2) r)
                              (next_neighbour a (bytes a v) q))
                            (fair a (previous_neighbour a p (bytes a r)) v q) ‖)
                          (fair_split a r v p q rest)
                          (λh1.
                            λh2.
                              both
                                (fair
                                  a
                                  p
                                  (Cons (Cell a) (Gap a p2 q2) r)
                                  (next_neighbour a (bytes a v) q))
                                (fair a (previous_neighbour a p (bytes a r)) v q)
                                (both
                                  (‖ And
                                    (Equal (Option a) p2 p)
                                    (Equal
                                      (Option a)
                                      q2
                                      (next_neighbour
                                        a
                                        (bytes a r)
                                        (next_neighbour a (bytes a v) q))) ‖)
                                  (fair a p r (next_neighbour a (bytes a v) q))
                                  (use_and
                                    (Equal (Option a) p2 p)
                                    (Equal
                                      (Option a)
                                      q2
                                      (next_neighbour a (bytes a (list_append (Cell a) r v)) q))
                                    (‖ And
                                      (Equal (Option a) p2 p)
                                      (Equal
                                        (Option a)
                                        q2
                                        (next_neighbour
                                          a
                                          (bytes a r)
                                          (next_neighbour a (bytes a v) q))) ‖)
                                    k
                                    (λe1.
                                      λe2.
                                        both
                                          (Equal (Option a) p2 p)
                                          (Equal
                                            (Option a)
                                            q2
                                            (next_neighbour
                                              a
                                              (bytes a r)
                                              (next_neighbour a (bytes a v) q)))
                                          e1
                                          (trans
                                            (Option a)
                                            q2
                                            (next_neighbour
                                              a
                                              (bytes a (list_append (Cell a) r v))
                                              q)
                                            (next_neighbour
                                              a
                                              (bytes a r)
                                              (next_neighbour a (bytes a v) q))
                                            e2
                                            (trans
                                              (Option a)
                                              (next_neighbour
                                                a
                                                (bytes a (list_append (Cell a) r v))
                                                q)
                                              (next_neighbour
                                                a
                                                (list_append a (bytes a r) (bytes a v))
                                                q)
                                              (next_neighbour
                                                a
                                                (bytes a r)
                                                (next_neighbour a (bytes a v) q))
                                              (cong
                                                (List a)
                                                (Option a)
                                                (bytes a (list_append (Cell a) r v))
                                                (list_append a (bytes a r) (bytes a v))
                                                (λt. next_neighbour a t q)
                                                (bytes_append a r v))
                                              (next_append a (bytes a r) (bytes a v) q)))))
                                  h1)
                                h2))
      }
  }

fn sound_at
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (f : Bool)
      (r : Regex (Item c))
      (u : List (Cell a))
    : Omega =
  (p : Option a)
    → (q : Option a)
    → fair a p u q → lang a c has word
    (compiled c f r)
    u → found_lang a c has word r p
    (bytes a u)
    q

theorem skipped
      (a : Type) (c : Type) (has : c → a → Bool) (word : a → Bool) (ws : List (List (Cell a)))
    : list_all (List (Cell a)) (lang a c has word (Sym (Probe c) (AnyGap c))) ws
      → Equal (List a) (bytes a (list_concat (Cell a) ws)) (Nil a) =
  match ws {
    Nil ↦ λh. Proved;
    Cons w rest ↦
      λh.
        use_and
          (lang a c has word (Sym (Probe c) (AnyGap c)) w)
          (list_all (List (Cell a)) (lang a c has word (Sym (Probe c) (AnyGap c))) rest)
          (Equal
            (List a)
            (bytes a (list_append (Cell a) w (list_concat (Cell a) rest)))
            (Nil a))
          h
          (λh1.
            λh2.
              trans
                (List a)
                (bytes a (list_append (Cell a) w (list_concat (Cell a) rest)))
                (list_append a (bytes a w) (bytes a (list_concat (Cell a) rest)))
                (Nil a)
                (bytes_append a w (list_concat (Cell a) rest))
                (trans
                  (List a)
                  (list_append a (bytes a w) (bytes a (list_concat (Cell a) rest)))
                  (bytes a (list_concat (Cell a) rest))
                  (Nil a)
                  (cong
                    (List a)
                    (List a)
                    (bytes a w)
                    (Nil a)
                    (λt. list_append a t (bytes a (list_concat (Cell a) rest)))
                    (one_skipped a c has word w h1))
                  (skipped a c has word rest h2)))
  }

theorem one_skipped
      (a : Type) (c : Type) (has : c → a → Bool) (word : a → Bool) (w : List (Cell a))
    : lang a c has word (Sym (Probe c) (AnyGap c)) w → Equal (List a) (bytes a w) (Nil a) =
  match w {
    Nil ↦ λh. absurd h;
    Cons z rest ↦
      match z {
        Put x ↦
          λh.
            use_and
              (Equal Bool False True)
              (Equal (List (Cell a)) rest (Nil (Cell a)))
              (Equal (List a) (Cons a x (bytes a rest)) (Nil a))
              h
              (λk. λe. absurd k);
        Gap p q ↦
          λh.
            use_and
              (Equal Bool True True)
              (Equal (List (Cell a)) rest (Nil (Cell a)))
              (Equal (List a) (bytes a rest) (Nil a))
              h
              (λk. λe. cong (List (Cell a)) (List a) rest (Nil (Cell a)) (bytes a) e)
      }
  }

theorem use_sym
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (b : Probe c)
      (g : Omega)
      (w : List (Cell a))
    : lang a c has word (Sym (Probe c) b) w
      → ((z : Cell a)
          → Equal
          (List (Cell a))
          (Cons (Cell a) z (Nil (Cell a)))
          w
          → Equal
          Bool
          (probe a c has word b z)
          True
          → g)
      → g =
  match w {
    Nil ↦ λh. λk. absurd h;
    Cons z rest ↦
      λh.
        λk.
          use_and
            (Equal Bool (probe a c has word b z) True)
            (Equal (List (Cell a)) rest (Nil (Cell a)))
            g
            h
            (λh1.
              λe.
                k
                  z
                  (cong
                    (List (Cell a))
                    (List (Cell a))
                    (Nil (Cell a))
                    rest
                    (Cons (Cell a) z)
                    (sym (List (Cell a)) rest (Nil (Cell a)) e))
                  h1)
  }

theorem use_atom
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (b : Probe c)
      (u : List (Cell a))
      (g : Omega)
      (f : Bool)
    : lang a c has word (atom c f b) u
      → ((v : List (Cell a))
          → (z : Cell a)
          → Equal
          (List a)
          (bytes a v)
          (Nil a)
          → Equal
          (List (Cell a))
          (list_append (Cell a) v (Cons (Cell a) z (Nil (Cell a))))
          u
          → Equal
          Bool
          (probe a c has word b z)
          True
          → g)
      → g =
  match f {
    False ↦ λh. λk. use_sym a c has word b g u h (λz. λe. λt. k (Nil (Cell a)) z Proved e t);
    True ↦
      λh.
        λk.
          elim_trunc
            g
            (λs.
              match s {
                MkSplit v w e hv hw ↦
                  use_sym
                    a
                    c
                    has
                    word
                    b
                    g
                    w
                    hw
                    (λz.
                      λe2.
                        λt.
                          k
                            v
                            z
                            (elim_trunc
                              (Equal (List a) (bytes a v) (Nil a))
                              (λps.
                                match ps {
                                  MkPieces ws ew all ↦
                                    trans
                                      (List a)
                                      (bytes a v)
                                      (bytes a (list_concat (Cell a) ws))
                                      (Nil a)
                                      (cong
                                        (List (Cell a))
                                        (List a)
                                        v
                                        (list_concat (Cell a) ws)
                                        (bytes a)
                                        (sym (List (Cell a)) (list_concat (Cell a) ws) v ew))
                                      (skipped a c has word ws all)
                                })
                              hv)
                            (trans
                              (List (Cell a))
                              (list_append (Cell a) v (Cons (Cell a) z (Nil (Cell a))))
                              (list_append (Cell a) v w)
                              u
                              (cong
                                (List (Cell a))
                                (List (Cell a))
                                (Cons (Cell a) z (Nil (Cell a)))
                                w
                                (list_append (Cell a) v)
                                e2)
                              e)
                            t)
              })
            h
  }

theorem tail_bytes
      (a : Type) (v : List (Cell a)) (z : Cell a) (u : List (Cell a))
    : Equal (List a) (bytes a v) (Nil a)
      → Equal (List (Cell a)) (list_append (Cell a) v (Cons (Cell a) z (Nil (Cell a)))) u
      → Equal (List a) (bytes a (Cons (Cell a) z (Nil (Cell a)))) (bytes a u) =
  λe.
    λe2.
      trans
        (List a)
        (bytes a (Cons (Cell a) z (Nil (Cell a))))
        (list_append a (bytes a v) (bytes a (Cons (Cell a) z (Nil (Cell a)))))
        (bytes a u)
        (cong
          (List a)
          (List a)
          (Nil a)
          (bytes a v)
          (λt. list_append a t (bytes a (Cons (Cell a) z (Nil (Cell a)))))
          (sym (List a) (bytes a v) (Nil a) e))
        (trans
          (List a)
          (list_append a (bytes a v) (bytes a (Cons (Cell a) z (Nil (Cell a)))))
          (bytes a (list_append (Cell a) v (Cons (Cell a) z (Nil (Cell a)))))
          (bytes a u)
          (sym
            (List a)
            (bytes a (list_append (Cell a) v (Cons (Cell a) z (Nil (Cell a)))))
            (list_append a (bytes a v) (bytes a (Cons (Cell a) z (Nil (Cell a)))))
            (bytes_append a v (Cons (Cell a) z (Nil (Cell a)))))
          (cong
            (List (Cell a))
            (List a)
            (list_append (Cell a) v (Cons (Cell a) z (Nil (Cell a))))
            u
            (bytes a)
            e2))

theorem take_last
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (s : c)
      (p : Option a)
      (q : Option a)
      (z : Cell a)
    : Equal Bool (probe a c has word (Eat c s) z) True
      → found_lang a c has word
        (Sym (Item c) (Take c s))
        p
        (bytes a (Cons (Cell a) z (Nil (Cell a))))
        q =
  match z {
    Gap _ _ ↦ λh. absurd h;
    Put x ↦ λh. both (Equal Bool (has s x) True) (Equal (List a) (Nil a) (Nil a)) h Proved
  }

theorem edge_last
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (e : Edge)
      (p : Option a)
      (q : Option a)
      (z : Cell a)
    : fair a p (Cons (Cell a) z (Nil (Cell a))) q
      → Equal Bool (probe a c has word (Look c e) z) True
      → found_lang a c has word
        (Sym (Item c) (At c e))
        p
        (bytes a (Cons (Cell a) z (Nil (Cell a))))
        q =
  match z {
    Put x ↦ λk. λh. absurd h;
    Gap p2 q2 ↦
      λk.
        λh.
          use_and
            (‖ And (Equal (Option a) p2 p) (Equal (Option a) q2 q) ‖)
            (Equal Bool True True)
            (found_lang a c has word (Sym (Item c) (At c e)) p (Nil a) q)
            k
            (λk1.
              λt.
                use_and
                  (Equal (Option a) p2 p)
                  (Equal (Option a) q2 q)
                  (found_lang a c has word (Sym (Item c) (At c e)) p (Nil a) q)
                  k1
                  (λe1.
                    λe2.
                      both
                        (Equal Bool (edge_holds a word e p q) True)
                        (Equal (List a) (Nil a) (Nil a))
                        (carry
                          (Option a)
                          (λt2. Equal Bool (edge_holds a word e p t2) True)
                          q2
                          q
                          e2
                          (carry
                            (Option a)
                            (λt2. Equal Bool (edge_holds a word e t2 q2) True)
                            p2
                            p
                            e1
                            h))
                        Proved))
  }

fn all_bytes (a : Type) (ws : List (List (Cell a))) : List (List a) =
  match ws {
    Nil ↦ Nil (List a);
    Cons w r ↦ Cons (List a) (bytes a w) (all_bytes a r)
  }

theorem concat_bytes
      (a : Type) (ws : List (List (Cell a)))
    : Equal (List a) (list_concat a (all_bytes a ws)) (bytes a (list_concat (Cell a) ws)) =
  match ws {
    Nil ↦ Proved;
    Cons w r ↦
      trans
        (List a)
        (list_append a (bytes a w) (list_concat a (all_bytes a r)))
        (list_append a (bytes a w) (bytes a (list_concat (Cell a) r)))
        (bytes a (list_append (Cell a) w (list_concat (Cell a) r)))
        (cong
          (List a)
          (List a)
          (list_concat a (all_bytes a r))
          (bytes a (list_concat (Cell a) r))
          (list_append a (bytes a w))
          (concat_bytes a r))
        (sym
          (List a)
          (bytes a (list_append (Cell a) w (list_concat (Cell a) r)))
          (list_append a (bytes a w) (bytes a (list_concat (Cell a) r)))
          (bytes_append a w (list_concat (Cell a) r)))
  }

theorem chain_sound
      (a : Type)
      (l : List (Cell a) → Omega)
      (m : Option a → List a → Option a → Omega)
      (ih : (u : List (Cell a))
        → (p : Option a)
        → (q : Option a)
        → fair
        a
        p
        u
        q
        → l
        u
        → m
        p
        (bytes a u)
        q)
      (ws : List (List (Cell a)))
    : (p : Option a)
      → (q : Option a)
      → fair a p (list_concat (Cell a) ws) q
      → list_all (List (Cell a)) l ws
      → repeat_chain a m p (all_bytes a ws) q =
  match ws {
    Nil ↦ λp. λq. λk. λh. Proved;
    Cons w r ↦
      λp.
        λq.
          λk.
            λh.
              use_and
                (fair a p w (next_neighbour a (bytes a (list_concat (Cell a) r)) q))
                (fair a (previous_neighbour a p (bytes a w)) (list_concat (Cell a) r) q)
                (repeat_chain a m p (Cons (List a) (bytes a w) (all_bytes a r)) q)
                (fair_split a w (list_concat (Cell a) r) p q k)
                (λk1.
                  λk2.
                    use_and
                      (l w)
                      (list_all (List (Cell a)) l r)
                      (repeat_chain a m p (Cons (List a) (bytes a w) (all_bytes a r)) q)
                      h
                      (λh1.
                        λh2.
                          both
                            (m
                              p
                              (bytes a w)
                              (next_neighbour a (list_concat a (all_bytes a r)) q))
                            (repeat_chain
                              a
                              m
                              (previous_neighbour a p (bytes a w))
                              (all_bytes a r)
                              q)
                            (carry
                              (List a)
                              (λt. m p (bytes a w) (next_neighbour a t q))
                              (bytes a (list_concat (Cell a) r))
                              (list_concat a (all_bytes a r))
                              (sym
                                (List a)
                                (list_concat a (all_bytes a r))
                                (bytes a (list_concat (Cell a) r))
                                (concat_bytes a r))
                              (ih
                                w
                                p
                                (next_neighbour a (bytes a (list_concat (Cell a) r)) q)
                                k1
                                h1))
                            (chain_sound
                              a
                              l
                              m
                              ih
                              r
                              (previous_neighbour a p (bytes a w))
                              q
                              k2
                              h2)))
  }

theorem sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (f : Bool)
      (r : Regex (Item c))
    : (u : List (Cell a)) → sound_at a c has word f r u =
  match r {
    Fail ↦ λu. λp. λq. λk. λh. h;
    Eps ↦ λu. λp. λq. λk. λh. cong (List (Cell a)) (List a) u (Nil (Cell a)) (bytes a) h;
    Sym i ↦
      match i {
        Take s ↦
          λu.
            λp.
              λq.
                λk.
                  λh.
                    use_atom
                      a
                      c
                      has
                      word
                      (Eat c s)
                      u
                      (found_lang a c has word (Sym (Item c) (Take c s)) p (bytes a u) q)
                      f
                      h
                      (λv.
                        λz.
                          λe.
                            λe2.
                              λt.
                                carry
                                  (List a)
                                  (λb. found_lang a c has word (Sym (Item c) (Take c s)) p b q)
                                  (bytes a (Cons (Cell a) z (Nil (Cell a))))
                                  (bytes a u)
                                  (tail_bytes a v z u e e2)
                                  (take_last a c has word s p q z t));
        At g ↦
          λu.
            λp.
              λq.
                λk.
                  λh.
                    use_atom
                      a
                      c
                      has
                      word
                      (Look c g)
                      u
                      (found_lang a c has word (Sym (Item c) (At c g)) p (bytes a u) q)
                      f
                      h
                      (λv.
                        λz.
                          λe.
                            λe2.
                              λt.
                                use_and
                                  (fair
                                    a
                                    p
                                    v
                                    (next_neighbour
                                      a
                                      (bytes a (Cons (Cell a) z (Nil (Cell a))))
                                      q))
                                  (fair
                                    a
                                    (previous_neighbour a p (bytes a v))
                                    (Cons (Cell a) z (Nil (Cell a)))
                                    q)
                                  (found_lang
                                    a
                                    c
                                    has
                                    word
                                    (Sym (Item c) (At c g))
                                    p
                                    (bytes a u)
                                    q)
                                  (fair_split
                                    a
                                    v
                                    (Cons (Cell a) z (Nil (Cell a)))
                                    p
                                    q
                                    (carry
                                      (List (Cell a))
                                      (λb. fair a p b q)
                                      u
                                      (list_append (Cell a) v (Cons (Cell a) z (Nil (Cell a))))
                                      (sym
                                        (List (Cell a))
                                        (list_append
                                          (Cell a)
                                          v
                                          (Cons (Cell a) z (Nil (Cell a))))
                                        u
                                        e2)
                                      k))
                                  (λk1.
                                    λk2.
                                      carry
                                        (List a)
                                        (λb.
                                          found_lang a c has word (Sym (Item c) (At c g)) p b q)
                                        (bytes a (Cons (Cell a) z (Nil (Cell a))))
                                        (bytes a u)
                                        (tail_bytes a v z u e e2)
                                        (edge_last
                                          a
                                          c
                                          has
                                          word
                                          g
                                          p
                                          q
                                          z
                                          (carry
                                            (List a)
                                            (λb.
                                              fair
                                                a
                                                (previous_neighbour a p b)
                                                (Cons (Cell a) z (Nil (Cell a)))
                                                q)
                                            (bytes a v)
                                            (Nil a)
                                            e
                                            k2)
                                          t)))
      };
    Alt l m ↦
      λu.
        λp.
          λq.
            λk.
              λh.
                use_or
                  (lang a c has word (compiled c f l) u)
                  (lang a c has word (compiled c f m) u)
                  (found_lang a c has word (Alt (Item c) l m) p (bytes a u) q)
                  h
                  (λh1.
                    trunc_intro
                      (Inl
                        (found_lang a c has word l p (bytes a u) q)
                        (found_lang a c has word m p (bytes a u) q)
                        (sound a c has word f l u p q k h1)))
                  (λh1.
                    trunc_intro
                      (Inr
                        (found_lang a c has word l p (bytes a u) q)
                        (found_lang a c has word m p (bytes a u) q)
                        (sound a c has word f m u p q k h1)));
    Cat l m ↦
      λu.
        λp.
          λq.
            λk.
              λh.
                elim_trunc
                  (found_lang a c has word (Cat (Item c) l m) p (bytes a u) q)
                  (λs.
                    match s {
                      MkSplit v w e hv hw ↦
                        use_and
                          (fair a p v (next_neighbour a (bytes a w) q))
                          (fair a (previous_neighbour a p (bytes a v)) w q)
                          (found_lang a c has word (Cat (Item c) l m) p (bytes a u) q)
                          (fair_split
                            a
                            v
                            w
                            p
                            q
                            (carry
                              (List (Cell a))
                              (λb. fair a p b q)
                              u
                              (list_append (Cell a) v w)
                              (sym (List (Cell a)) (list_append (Cell a) v w) u e)
                              k))
                          (λk1.
                            λk2.
                              trunc_intro
                                (MkJoined
                                  a
                                  (found_lang a c has word l)
                                  (found_lang a c has word m)
                                  p
                                  (bytes a u)
                                  q
                                  (bytes a v)
                                  (bytes a w)
                                  (trans
                                    (List a)
                                    (list_append a (bytes a v) (bytes a w))
                                    (bytes a (list_append (Cell a) v w))
                                    (bytes a u)
                                    (sym
                                      (List a)
                                      (bytes a (list_append (Cell a) v w))
                                      (list_append a (bytes a v) (bytes a w))
                                      (bytes_append a v w))
                                    (cong
                                      (List (Cell a))
                                      (List a)
                                      (list_append (Cell a) v w)
                                      u
                                      (bytes a)
                                      e))
                                  (sound
                                    a
                                    c
                                    has
                                    word
                                    f
                                    l
                                    v
                                    p
                                    (next_neighbour a (bytes a w) q)
                                    k1
                                    hv)
                                  (sound
                                    a
                                    c
                                    has
                                    word
                                    f
                                    m
                                    w
                                    (previous_neighbour a p (bytes a v))
                                    q
                                    k2
                                    hw)))
                    })
                  h;
    Star l ↦
      λu.
        λp.
          λq.
            λk.
              λh.
                elim_trunc
                  (found_lang a c has word (Star (Item c) l) p (bytes a u) q)
                  (λs.
                    match s {
                      MkPieces ws e all ↦
                        trunc_intro
                          (MkRepeated
                            a
                            (found_lang a c has word l)
                            p
                            (bytes a u)
                            q
                            (all_bytes a ws)
                            (trans
                              (List a)
                              (list_concat a (all_bytes a ws))
                              (bytes a (list_concat (Cell a) ws))
                              (bytes a u)
                              (concat_bytes a ws)
                              (cong
                                (List (Cell a))
                                (List a)
                                (list_concat (Cell a) ws)
                                u
                                (bytes a)
                                e))
                            (chain_sound
                              a
                              (lang a c has word (compiled c f l))
                              (found_lang a c has word l)
                              (sound a c has word f l)
                              ws
                              p
                              q
                              (carry
                                (List (Cell a))
                                (λb. fair a p b q)
                                u
                                (list_concat (Cell a) ws)
                                (sym (List (Cell a)) (list_concat (Cell a) ws) u e)
                                k)
                              all))
                    })
                  h
  }

theorem fair_gaps
      (a : Type) (p : Option a) (q : Option a) (n : Nat) (u : List (Cell a)) (q0 : Option a)
    : Equal (Option a) q (next_neighbour a (bytes a u) q0)
      → fair a p u q0
      → fair a p (list_append (Cell a) (gaps a n p q) u) q0 =
  match n {
    Zero ↦ λe. λk. k;
    Suc m ↦
      λe.
        λk.
          both
            (‖ And
              (Equal (Option a) p p)
              (Equal
                (Option a)
                q
                (next_neighbour a (bytes a (list_append (Cell a) (gaps a m p q) u)) q0)) ‖)
            (fair a p (list_append (Cell a) (gaps a m p q) u) q0)
            (both
              (Equal (Option a) p p)
              (Equal
                (Option a)
                q
                (next_neighbour a (bytes a (list_append (Cell a) (gaps a m p q) u)) q0))
              Refl
              (trans
                (Option a)
                q
                (next_neighbour a (bytes a u) q0)
                (next_neighbour a (bytes a (list_append (Cell a) (gaps a m p q) u)) q0)
                e
                (cong
                  (List a)
                  (Option a)
                  (bytes a u)
                  (bytes a (list_append (Cell a) (gaps a m p q) u))
                  (λt. next_neighbour a t q0)
                  (sym
                    (List a)
                    (bytes a (list_append (Cell a) (gaps a m p q) u))
                    (bytes a u)
                    (gaps_bytes a p q m u)))))
            (fair_gaps a p q m u q0 e k)
  }

theorem gaps_bytes
      (a : Type) (p : Option a) (q : Option a) (n : Nat) (u : List (Cell a))
    : Equal (List a) (bytes a (list_append (Cell a) (gaps a n p q) u)) (bytes a u) =
  match n {
    Zero ↦ Refl;
    Suc m ↦ gaps_bytes a p q m u
  }

theorem cells_bytes
      (a : Type) (m : Option a → Option a → Nat) (w : List a)
    : (p : Option a) → Equal (List a) (bytes a (cells a m p w)) w =
  match w {
    Nil ↦ λp. only_gaps a p (None a) (m p (None a));
    Cons x r ↦
      λp.
        trans
          (List a)
          (bytes a (cells a m p (Cons a x r)))
          (Cons a x (bytes a (cells a m (Some a x) r)))
          (Cons a x r)
          (gaps_bytes
            a
            p
            (Some a x)
            (m p (Some a x))
            (Cons (Cell a) (Put a x) (cells a m (Some a x) r)))
          (cong
            (List a)
            (List a)
            (bytes a (cells a m (Some a x) r))
            r
            (Cons a x)
            (cells_bytes a m r (Some a x)))
  }

theorem only_gaps
      (a : Type) (p : Option a) (q : Option a) (n : Nat)
    : Equal (List a) (bytes a (gaps a n p q)) (Nil a) =
  match n {
    Zero ↦ Proved;
    Suc m ↦ only_gaps a p q m
  }

theorem fair_only
      (a : Type) (p : Option a) (q : Option a) (n : Nat)
    : fair a p (gaps a n p q) q =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      both
        (‖ And
          (Equal (Option a) p p)
          (Equal (Option a) q (next_neighbour a (bytes a (gaps a m p q)) q)) ‖)
        (fair a p (gaps a m p q) q)
        (both
          (Equal (Option a) p p)
          (Equal (Option a) q (next_neighbour a (bytes a (gaps a m p q)) q))
          Refl
          (cong
            (List a)
            (Option a)
            (Nil a)
            (bytes a (gaps a m p q))
            (λt. next_neighbour a t q)
            (sym (List a) (bytes a (gaps a m p q)) (Nil a) (only_gaps a p q m))))
        (fair_only a p q m)
  }

theorem fair_cells
      (a : Type) (m : Option a → Option a → Nat) (w : List a)
    : (p : Option a) → fair a p (cells a m p w) (None a) =
  match w {
    Nil ↦ λp. fair_only a p (None a) (m p (None a));
    Cons x r ↦
      λp.
        fair_gaps
          a
          p
          (Some a x)
          (m p (Some a x))
          (Cons (Cell a) (Put a x) (cells a m (Some a x) r))
          (None a)
          Refl
          (fair_cells a m r (Some a x))
  }

theorem search_line_sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (line : List a)
    : Equal Bool (search_line a c has word r line) True
      → (‖ Occurrence a (found_lang a c has word r) line ‖) =
  λh.
    let
      es : List Edge = edges c r;
      m : (Option a → Option a → Nat) = copies a word es;
      w : List (Cell a) = cells a m (None a) line
    in
      elim_trunc
        (‖ Occurrence a (found_lang a c has word r) line ‖)
        (λs.
          match s {
            MkInfix b u v e hu ↦
              use_and
                (fair
                  a
                  (None a)
                  b
                  (next_neighbour a (bytes a (list_append (Cell a) u v)) (None a)))
                (fair
                  a
                  (previous_neighbour a (None a) (bytes a b))
                  (list_append (Cell a) u v)
                  (None a))
                (‖ Occurrence a (found_lang a c has word r) line ‖)
                (fair_split
                  a
                  b
                  (list_append (Cell a) u v)
                  (None a)
                  (None a)
                  (carry
                    (List (Cell a))
                    (λt. fair a (None a) t (None a))
                    w
                    (list_append (Cell a) b (list_append (Cell a) u v))
                    (sym
                      (List (Cell a))
                      (list_append (Cell a) b (list_append (Cell a) u v))
                      w
                      e)
                    (fair_cells a m line (None a))))
                (λk1.
                  λk2.
                    use_and
                      (fair
                        a
                        (previous_neighbour a (None a) (bytes a b))
                        u
                        (next_neighbour a (bytes a v) (None a)))
                      (fair
                        a
                        (previous_neighbour
                          a
                          (previous_neighbour a (None a) (bytes a b))
                          (bytes a u))
                        v
                        (None a))
                      (‖ Occurrence a (found_lang a c has word r) line ‖)
                      (fair_split a u v (previous_neighbour a (None a) (bytes a b)) (None a) k2)
                      (λk3.
                        λk4.
                          trunc_intro
                            (MkOccurrence
                              a
                              (found_lang a c has word r)
                              line
                              (bytes a b)
                              (bytes a u)
                              (bytes a v)
                              (trans
                                (List a)
                                (list_append
                                  a
                                  (bytes a b)
                                  (list_append a (bytes a u) (bytes a v)))
                                (bytes a (list_append (Cell a) b (list_append (Cell a) u v)))
                                line
                                (trans
                                  (List a)
                                  (list_append
                                    a
                                    (bytes a b)
                                    (list_append a (bytes a u) (bytes a v)))
                                  (list_append
                                    a
                                    (bytes a b)
                                    (bytes a (list_append (Cell a) u v)))
                                  (bytes a (list_append (Cell a) b (list_append (Cell a) u v)))
                                  (cong
                                    (List a)
                                    (List a)
                                    (list_append a (bytes a u) (bytes a v))
                                    (bytes a (list_append (Cell a) u v))
                                    (list_append a (bytes a b))
                                    (sym
                                      (List a)
                                      (bytes a (list_append (Cell a) u v))
                                      (list_append a (bytes a u) (bytes a v))
                                      (bytes_append a u v)))
                                  (sym
                                    (List a)
                                    (bytes
                                      a
                                      (list_append (Cell a) b (list_append (Cell a) u v)))
                                    (list_append
                                      a
                                      (bytes a b)
                                      (bytes a (list_append (Cell a) u v)))
                                    (bytes_append a b (list_append (Cell a) u v))))
                                (trans
                                  (List a)
                                  (bytes a (list_append (Cell a) b (list_append (Cell a) u v)))
                                  (bytes a w)
                                  line
                                  (cong
                                    (List (Cell a))
                                    (List a)
                                    (list_append (Cell a) b (list_append (Cell a) u v))
                                    w
                                    (bytes a)
                                    e)
                                  (cells_bytes a m line (None a))))
                              (sound
                                a
                                c
                                has
                                word
                                (any_inner es)
                                r
                                u
                                (previous_neighbour a (None a) (bytes a b))
                                (next_neighbour a (bytes a v) (None a))
                                k3
                                hu))))
          })
        (regex_search_sound
          (Cell a)
          (Probe c)
          (probe a c has word)
          (compiled c (any_inner es) r)
          w
          h)
```

### Search completeness

Budget lemmas allocate sufficient gaps around each boundary of a byte
witness. The compiled expression accepts that span of cells.

```ken
fn le (a : Nat) (b : Nat) : Omega = Equal Bool (leq_nat a b) True

fn app (t : Type) (u : List t) (v : List t) : List t = list_append t u v

theorem stitch
      (t : Type)
      (g1 : List t)
      (b1 : List t)
      (h1 : List t)
      (g2 : List t)
      (b2 : List t)
      (h2 : List t)
      (m : List t)
    : Equal (List t) (app t h1 g2) m
      → Equal
        (List t)
        (app t (app t g1 (app t b1 h1)) (app t g2 (app t b2 h2)))
        (app t g1 (app t (app t b1 (app t m b2)) h2)) =
  λe.
    trans
      (List t)
      (app t (app t g1 (app t b1 h1)) (app t g2 (app t b2 h2)))
      (app t g1 (app t (app t b1 h1) (app t g2 (app t b2 h2))))
      (app t g1 (app t (app t b1 (app t m b2)) h2))
      ((proof assoc for list_append) t g1 (app t b1 h1) (app t g2 (app t b2 h2)))
      (cong
        (List t)
        (List t)
        (app t (app t b1 h1) (app t g2 (app t b2 h2)))
        (app t (app t b1 (app t m b2)) h2)
        (app t g1)
        (trans
          (List t)
          (app t (app t b1 h1) (app t g2 (app t b2 h2)))
          (app t b1 (app t h1 (app t g2 (app t b2 h2))))
          (app t (app t b1 (app t m b2)) h2)
          ((proof assoc for list_append) t b1 h1 (app t g2 (app t b2 h2)))
          (trans
            (List t)
            (app t b1 (app t h1 (app t g2 (app t b2 h2))))
            (app t b1 (app t (app t m b2) h2))
            (app t (app t b1 (app t m b2)) h2)
            (cong
              (List t)
              (List t)
              (app t h1 (app t g2 (app t b2 h2)))
              (app t (app t m b2) h2)
              (app t b1)
              (trans
                (List t)
                (app t h1 (app t g2 (app t b2 h2)))
                (app t (app t h1 g2) (app t b2 h2))
                (app t (app t m b2) h2)
                (sym
                  (List t)
                  (app t (app t h1 g2) (app t b2 h2))
                  (app t h1 (app t g2 (app t b2 h2)))
                  ((proof assoc for list_append) t h1 g2 (app t b2 h2)))
                (trans
                  (List t)
                  (app t (app t h1 g2) (app t b2 h2))
                  (app t m (app t b2 h2))
                  (app t (app t m b2) h2)
                  (cong (List t) (List t) (app t h1 g2) m (λz. app t z (app t b2 h2)) e)
                  (sym
                    (List t)
                    (app t (app t m b2) h2)
                    (app t m (app t b2 h2))
                    ((proof assoc for list_append) t m b2 h2)))))
            (sym
              (List t)
              (app t (app t b1 (app t m b2)) h2)
              (app t b1 (app t (app t m b2) h2))
              ((proof assoc for list_append) t b1 (app t m b2) h2)))))

theorem tie_left
      (t : Type) (h : List t) (g : List t) (b : List t) (m : List t)
    : Equal (List t) (app t h g) m → Equal (List t) (app t h (app t g b)) (app t m b) =
  λe.
    trans
      (List t)
      (app t h (app t g b))
      (app t (app t h g) b)
      (app t m b)
      (sym
        (List t)
        (app t (app t h g) b)
        (app t h (app t g b))
        ((proof assoc for list_append) t h g b))
      (cong (List t) (List t) (app t h g) m (λz. app t z b) e)

theorem tie_right
      (t : Type) (g : List t) (b : List t) (h : List t) (k : List t) (m : List t)
    : Equal (List t) (app t h k) m
      → Equal (List t) (app t (app t g (app t b h)) k) (app t g (app t b m)) =
  λe.
    trans
      (List t)
      (app t (app t g (app t b h)) k)
      (app t g (app t (app t b h) k))
      (app t g (app t b m))
      ((proof assoc for list_append) t g (app t b h) k)
      (cong
        (List t)
        (List t)
        (app t (app t b h) k)
        (app t b m)
        (app t g)
        (trans
          (List t)
          (app t (app t b h) k)
          (app t b (app t h k))
          (app t b m)
          ((proof assoc for list_append) t b h k)
          (cong (List t) (List t) (app t h k) m (app t b) e)))

theorem gaps_add
      (a : Type) (p : Option a) (q : Option a) (j : Nat) (i : Nat)
    : Equal
        (List (Cell a))
        (app (Cell a) (gaps a i p q) (gaps a j p q))
        (gaps a (add j i) p q) =
  match i {
    Zero ↦ Refl;
    Suc k ↦
      cong
        (List (Cell a))
        (List (Cell a))
        (app (Cell a) (gaps a k p q) (gaps a j p q))
        (gaps a (add j k) p q)
        (Cons (Cell a) (Gap a p q))
        (gaps_add a p q j k)
  }

theorem gaps_make
      (a : Type) (p : Option a) (q : Option a) (j : Nat) (i : Nat) (n : Nat)
    : Equal Nat (add j i) n
      → Equal (List (Cell a)) (app (Cell a) (gaps a i p q) (gaps a j p q)) (gaps a n p q) =
  λe.
    trans
      (List (Cell a))
      (app (Cell a) (gaps a i p q) (gaps a j p q))
      (gaps a (add j i) p q)
      (gaps a n p q)
      (gaps_add a p q j i)
      (cong Nat (List (Cell a)) (add j i) n (λk. gaps a k p q) e)

theorem shuffle (x : Nat) (y : Nat) (z : Nat) : Equal Nat (add (add x y) z) (add (add x z) y) =
  trans
    Nat
    (add (add x y) z)
    (add x (add y z))
    (add (add x z) y)
    (sym Nat (add x (add y z)) (add (add x y) z) ((proof assoc for add) x y z))
    (trans
      Nat
      (add x (add y z))
      (add x (add z y))
      (add (add x z) y)
      (cong Nat Nat (add y z) (add z y) (add x) ((proof comm for add) y z))
      ((proof assoc for add) x z y))

theorem slack
      (x : Nat) (z : Nat) (n : Nat)
    : le (add x z) n → Equal Nat (add (add x (sub n (add x z))) z) n =
  λh.
    trans
      Nat
      (add (add x (sub n (add x z))) z)
      (add (add x z) (sub n (add x z)))
      n
      (shuffle x (sub n (add x z)) z)
      (trans
        Nat
        (add (add x z) (sub n (add x z)))
        (add (sub n (add x z)) (add x z))
        n
        ((proof comm for add) (add x z) (sub n (add x z)))
        ((proof add_cancel for sub) (add x z) n h))

fn front
      (a : Type) (m : Option a → Option a → Nat) (p : Option a) (u : List a)
    : List (Cell a) =
  match u {
    Nil ↦ Nil (Cell a);
    Cons x r ↦
      app
        (Cell a)
        (gaps a (m p (Some a x)) p (Some a x))
        (Cons (Cell a) (Put a x) (front a m (Some a x) r))
  }

fn body (a : Type) (m : Option a → Option a → Nat) (x : a) (r : List a) : List (Cell a) =
  Cons (Cell a) (Put a x) (front a m (Some a x) r)

theorem front_append
      (a : Type) (m : Option a → Option a → Nat) (u : List a)
    : (p : Option a)
      → (w : List a)
      → Equal
        (List (Cell a))
        (front a m p (list_append a u w))
        (app (Cell a) (front a m p u) (front a m (previous_neighbour a p u) w)) =
  match u {
    Nil ↦ λp. λw. Refl;
    Cons x r ↦
      λp.
        λw.
          trans
            (List (Cell a))
            (app
              (Cell a)
              (gaps a (m p (Some a x)) p (Some a x))
              (Cons (Cell a) (Put a x) (front a m (Some a x) (list_append a r w))))
            (app
              (Cell a)
              (gaps a (m p (Some a x)) p (Some a x))
              (app (Cell a) (body a m x r) (front a m (previous_neighbour a (Some a x) r) w)))
            (app
              (Cell a)
              (front a m p (Cons a x r))
              (front a m (previous_neighbour a (Some a x) r) w))
            (cong
              (List (Cell a))
              (List (Cell a))
              (front a m (Some a x) (list_append a r w))
              (app
                (Cell a)
                (front a m (Some a x) r)
                (front a m (previous_neighbour a (Some a x) r) w))
              (λz.
                app (Cell a) (gaps a (m p (Some a x)) p (Some a x)) (Cons (Cell a) (Put a x) z))
              (front_append a m r (Some a x) w))
            (sym
              (List (Cell a))
              (app
                (Cell a)
                (front a m p (Cons a x r))
                (front a m (previous_neighbour a (Some a x) r) w))
              (app
                (Cell a)
                (gaps a (m p (Some a x)) p (Some a x))
                (app (Cell a) (body a m x r) (front a m (previous_neighbour a (Some a x) r) w)))
              ((proof assoc for list_append)
                (Cell a)
                (gaps a (m p (Some a x)) p (Some a x))
                (body a m x r)
                (front a m (previous_neighbour a (Some a x) r) w)))
  }

fn idle (f : Bool) (s : Nat) : Omega = Equal Bool f False → Equal Nat s Zero

fn span
      (a : Type)
      (m : Option a → Option a → Nat)
      (p : Option a)
      (x : a)
      (r : List a)
      (q : Option a)
      (c : Nat)
      (d : Nat)
    : List (Cell a) =
  app
    (Cell a)
    (gaps a c p (Some a x))
    (app (Cell a) (body a m x r) (gaps a d (previous_neighbour a (Some a x) r) q))

data Short
      (a : Type) (l : List (Cell a) → Omega) (n : Nat) (p : Option a) (q : Option a)
    : Type
    where {
  MkShort : (c : Nat) → le c n → l (gaps a c p q) → Short a l n p q
}

data Long
      (a : Type)
      (f : Bool)
      (m : Option a → Option a → Nat)
      (l : List (Cell a) → Omega)
      (n : Nat)
      (k : Nat)
      (p : Option a)
      (x : a)
      (r : List a)
      (q : Option a)
    : Type
    where {
  MkLong :
    (c : Nat)
    → (d : Nat)
    → le c n
    → le d k
    → ((s : Nat) → idle f s → l (span a m p x r q (add c s) d))
    → Long a f m l n k p x r q
}

fn reach
      (a : Type)
      (f : Bool)
      (m : Option a → Option a → Nat)
      (l : List (Cell a) → Omega)
      (n : Option a → Option a → Nat)
      (p : Option a)
      (u : List a)
      (q : Option a)
    : Omega =
  match u {
    Nil ↦ ‖ Short a l (n p q) p q ‖;
    Cons x r ↦
      ‖ Long a f m l (n p (Some a x)) (n (previous_neighbour a (Some a x) r) q) p x r q ‖
  }

theorem widen
      (a : Type)
      (f : Bool)
      (m : Option a → Option a → Nat)
      (l : List (Cell a) → Omega)
      (l2 : List (Cell a) → Omega)
      (n : Option a → Option a → Nat)
      (n2 : Option a → Option a → Nat)
      (up : (w : List (Cell a)) → l w → l2 w)
      (more : (p : Option a) → (q : Option a) → le (n p q) (n2 p q))
      (p : Option a)
      (u : List a)
      (q : Option a)
    : reach a f m l n p u q → reach a f m l2 n2 p u q =
  match u {
    Nil ↦
      λh.
        elim_trunc
          (‖ Short a l2 (n2 p q) p q ‖)
          (λs.
            match s {
              MkShort c b t ↦
                trunc_intro
                  (MkShort
                    a
                    l2
                    (n2 p q)
                    p
                    q
                    c
                    ((proof trans for leq_nat) c (n p q) (n2 p q) b (more p q))
                    (up (gaps a c p q) t))
            })
          h;
    Cons x r ↦
      λh.
        elim_trunc
          (‖ Long
            a
            f
            m
            l2
            (n2 p (Some a x))
            (n2 (previous_neighbour a (Some a x) r) q)
            p
            x
            r
            q ‖)
          (λs.
            match s {
              MkLong c d b1 b2 t ↦
                trunc_intro
                  (MkLong
                    a
                    f
                    m
                    l2
                    (n2 p (Some a x))
                    (n2 (previous_neighbour a (Some a x) r) q)
                    p
                    x
                    r
                    q
                    c
                    d
                    ((proof trans for leq_nat)
                      c
                      (n p (Some a x))
                      (n2 p (Some a x))
                      b1
                      (more p (Some a x)))
                    ((proof trans for leq_nat)
                      d
                      (n (previous_neighbour a (Some a x) r) q)
                      (n2 (previous_neighbour a (Some a x) r) q)
                      b2
                      (more (previous_neighbour a (Some a x) r) q))
                    (λs2. λi. up (span a m p x r q (add c s2) d) (t s2 i)))
            })
          h
  }

theorem run_idle
      (a : Type)
      (f : Bool)
      (m : Option a → Option a → Nat)
      (quiet : (x : a) → (y : a) → idle f (m (Some a x) (Some a y)))
      (r : List a)
    : (x : a) → (y : a) → idle f (m (previous_neighbour a (Some a x) r) (Some a y)) =
  match r {
    Nil ↦ λx. λy. quiet x y;
    Cons z t ↦ λx. λy. run_idle a f m quiet t z y
  }

theorem idle_sub (f : Bool) (n : Nat) (k : Nat) : idle f n → idle f (sub n k) =
  λh.
    λe.
      trans
        Nat
        (sub n k)
        (sub Zero k)
        Zero
        (cong Nat Nat n Zero (λz. sub z k) (h e))
        ((proof zero_left for sub) k)

theorem join_long
      (a : Type)
      (f : Bool)
      (m : Option a → Option a → Nat)
      (quiet : (x : a) → (y : a) → idle f (m (Some a x) (Some a y)))
      (la : List (Cell a) → Omega)
      (lb : List (Cell a) → Omega)
      (lc : List (Cell a) → Omega)
      (na : Option a → Option a → Nat)
      (nb : Option a → Option a → Nat)
      (nc : Option a → Option a → Nat)
      (ab : (u : List (Cell a)) → (v : List (Cell a)) → la u → lb v → lc (app (Cell a) u v))
      (lo : (p : Option a) → (q : Option a) → le (na p q) (nc p q))
      (hi : (p : Option a) → (q : Option a) → le (nb p q) (nc p q))
      (mid : (p : Option a) → (q : Option a) → le (add (nb p q) (na p q)) (m p q))
      (p : Option a)
      (x : a)
      (v : List a)
      (y : a)
      (w : List a)
      (q : Option a)
    : reach a f m la na p (Cons a x v) (Some a y)
      → reach a f m lb nb (previous_neighbour a (Some a x) v) (Cons a y w) q
      → reach a f m lc nc p (Cons a x (list_append a v (Cons a y w))) q =
  λh.
    λk.
      let
        e : Option a = previous_neighbour a (Some a x) v;
        e2 : Option a = previous_neighbour a (Some a x) (list_append a v (Cons a y w));
        same : Equal (Option a) e2 (previous_neighbour a (Some a y) w) =
          last_append a v (Some a x) (Cons a y w)
      in
        elim_trunc
          (reach a f m lc nc p (Cons a x (list_append a v (Cons a y w))) q)
          (λs1.
            match s1 {
              MkLong c1 d1 b1 b2 t1 ↦
                elim_trunc
                  (reach a f m lc nc p (Cons a x (list_append a v (Cons a y w))) q)
                  (λs2.
                    match s2 {
                      MkLong c2 d2 b3 b4 t2 ↦
                        let
                          n : Nat = m e (Some a y);
                          gap : Nat = sub n (add c2 d1);
                          interval_count : le (add c2 d1) n =
                            (proof trans for leq_nat)
                              (add c2 d1)
                              (add (nb e (Some a y)) (na e (Some a y)))
                              n
                              (leq_nat_add_mono c2 (nb e (Some a y)) d1 (na e (Some a y)) b3 b2)
                              (mid e (Some a y));
                          here : lb (span a m e y w q (add c2 gap) d2) =
                            t2 gap (idle_sub f n (add c2 d1) (run_idle a f m quiet v x y))
                        in
                          trunc_intro
                            (MkLong
                              a
                              f
                              m
                              lc
                              (nc p (Some a x))
                              (nc e2 q)
                              p
                              x
                              (list_append a v (Cons a y w))
                              q
                              c1
                              d2
                              ((proof trans for leq_nat)
                                c1
                                (na p (Some a x))
                                (nc p (Some a x))
                                b1
                                (lo p (Some a x)))
                              (carry
                                (Option a)
                                (λz. le d2 (nc z q))
                                (previous_neighbour a (Some a y) w)
                                e2
                                (sym (Option a) e2 (previous_neighbour a (Some a y) w) same)
                                ((proof trans for leq_nat)
                                  d2
                                  (nb (previous_neighbour a (Some a y) w) q)
                                  (nc (previous_neighbour a (Some a y) w) q)
                                  b4
                                  (hi (previous_neighbour a (Some a y) w) q)))
                              (λs.
                                λi.
                                  carry
                                    (Option a)
                                    (λz.
                                      lc
                                        (app
                                          (Cell a)
                                          (gaps a (add c1 s) p (Some a x))
                                          (app
                                            (Cell a)
                                            (body a m x (list_append a v (Cons a y w)))
                                            (gaps a d2 z q))))
                                    (previous_neighbour a (Some a y) w)
                                    e2
                                    (sym (Option a) e2 (previous_neighbour a (Some a y) w) same)
                                    (carry
                                      (List (Cell a))
                                      (λz.
                                        lc
                                          (app
                                            (Cell a)
                                            (gaps a (add c1 s) p (Some a x))
                                            (app
                                              (Cell a)
                                              (Cons (Cell a) (Put a x) z)
                                              (gaps
                                                a
                                                d2
                                                (previous_neighbour a (Some a y) w)
                                                q))))
                                      (app
                                        (Cell a)
                                        (front a m (Some a x) v)
                                        (front a m e (Cons a y w)))
                                      (front a m (Some a x) (list_append a v (Cons a y w)))
                                      (sym
                                        (List (Cell a))
                                        (front a m (Some a x) (list_append a v (Cons a y w)))
                                        (app
                                          (Cell a)
                                          (front a m (Some a x) v)
                                          (front a m e (Cons a y w)))
                                        (front_append a m v (Some a x) (Cons a y w)))
                                      (carry
                                        (List (Cell a))
                                        lc
                                        (app
                                          (Cell a)
                                          (span a m p x v (Some a y) (add c1 s) d1)
                                          (span a m e y w q (add c2 gap) d2))
                                        (app
                                          (Cell a)
                                          (gaps a (add c1 s) p (Some a x))
                                          (app
                                            (Cell a)
                                            (app
                                              (Cell a)
                                              (body a m x v)
                                              (app
                                                (Cell a)
                                                (gaps a n e (Some a y))
                                                (body a m y w)))
                                            (gaps a d2 (previous_neighbour a (Some a y) w) q)))
                                        (stitch
                                          (Cell a)
                                          (gaps a (add c1 s) p (Some a x))
                                          (body a m x v)
                                          (gaps a d1 e (Some a y))
                                          (gaps a (add c2 gap) e (Some a y))
                                          (body a m y w)
                                          (gaps a d2 (previous_neighbour a (Some a y) w) q)
                                          (gaps a n e (Some a y))
                                          (gaps_make
                                            a
                                            e
                                            (Some a y)
                                            (add c2 gap)
                                            d1
                                            n
                                            (slack c2 d1 n interval_count)))
                                        (ab
                                          (span a m p x v (Some a y) (add c1 s) d1)
                                          (span a m e y w q (add c2 gap) d2)
                                          (t1 s i)
                                          here)))))
                    })
                  k
            })
          h

theorem join
      (a : Type)
      (f : Bool)
      (m : Option a → Option a → Nat)
      (quiet : (x : a) → (y : a) → idle f (m (Some a x) (Some a y)))
      (la : List (Cell a) → Omega)
      (lb : List (Cell a) → Omega)
      (lc : List (Cell a) → Omega)
      (na : Option a → Option a → Nat)
      (nb : Option a → Option a → Nat)
      (nc : Option a → Option a → Nat)
      (ab : (u : List (Cell a)) → (v : List (Cell a)) → la u → lb v → lc (app (Cell a) u v))
      (all : (p : Option a) → (q : Option a) → le (add (nb p q) (na p q)) (nc p q))
      (mid : (p : Option a) → (q : Option a) → le (add (nb p q) (na p q)) (m p q))
      (p : Option a)
      (v : List a)
      (w : List a)
      (q : Option a)
    : reach a f m la na p v (next_neighbour a w q)
      → reach a f m lb nb (previous_neighbour a p v) w q
      → reach a f m lc nc p (list_append a v w) q =
  let
    lo : ((p2 : Option a) → (q2 : Option a) → le (na p2 q2) (nc p2 q2)) =
      λp2.
        λq2.
          (proof trans for leq_nat)
            (na p2 q2)
            (add (nb p2 q2) (na p2 q2))
            (nc p2 q2)
            (leq_nat_add_right_bound (nb p2 q2) (na p2 q2))
            (all p2 q2);
    hi : ((p2 : Option a) → (q2 : Option a) → le (nb p2 q2) (nc p2 q2)) =
      λp2.
        λq2.
          (proof trans for leq_nat)
            (nb p2 q2)
            (add (nb p2 q2) (na p2 q2))
            (nc p2 q2)
            (leq_nat_add_left_bound (nb p2 q2) (na p2 q2))
            (all p2 q2)
  in
    match v {
      Nil ↦
        match w {
          Nil ↦
            λh.
              λk.
                elim_trunc
                  (‖ Short a lc (nc p q) p q ‖)
                  (λs1.
                    match s1 {
                      MkShort c1 b1 t1 ↦
                        elim_trunc
                          (‖ Short a lc (nc p q) p q ‖)
                          (λs2.
                            match s2 {
                              MkShort c2 b2 t2 ↦
                                trunc_intro
                                  (MkShort
                                    a
                                    lc
                                    (nc p q)
                                    p
                                    q
                                    (add c2 c1)
                                    ((proof trans for leq_nat)
                                      (add c2 c1)
                                      (add (nb p q) (na p q))
                                      (nc p q)
                                      (leq_nat_add_mono c2 (nb p q) c1 (na p q) b2 b1)
                                      (all p q))
                                    (carry
                                      (List (Cell a))
                                      lc
                                      (app (Cell a) (gaps a c1 p q) (gaps a c2 p q))
                                      (gaps a (add c2 c1) p q)
                                      (gaps_add a p q c2 c1)
                                      (ab (gaps a c1 p q) (gaps a c2 p q) t1 t2)))
                            })
                          k
                    })
                  h;
          Cons y w2 ↦
            λh.
              λk.
                elim_trunc
                  (‖ Long
                    a
                    f
                    m
                    lc
                    (nc p (Some a y))
                    (nc (previous_neighbour a (Some a y) w2) q)
                    p
                    y
                    w2
                    q ‖)
                  (λs1.
                    match s1 {
                      MkShort c1 b1 t1 ↦
                        elim_trunc
                          (‖ Long
                            a
                            f
                            m
                            lc
                            (nc p (Some a y))
                            (nc (previous_neighbour a (Some a y) w2) q)
                            p
                            y
                            w2
                            q ‖)
                          (λs2.
                            match s2 {
                              MkLong c2 d2 b2 b3 t2 ↦
                                trunc_intro
                                  (MkLong
                                    a
                                    f
                                    m
                                    lc
                                    (nc p (Some a y))
                                    (nc (previous_neighbour a (Some a y) w2) q)
                                    p
                                    y
                                    w2
                                    q
                                    (add c2 c1)
                                    d2
                                    ((proof trans for leq_nat)
                                      (add c2 c1)
                                      (add (nb p (Some a y)) (na p (Some a y)))
                                      (nc p (Some a y))
                                      (leq_nat_add_mono
                                        c2
                                        (nb p (Some a y))
                                        c1
                                        (na p (Some a y))
                                        b2
                                        b1)
                                      (all p (Some a y)))
                                    ((proof trans for leq_nat)
                                      d2
                                      (nb (previous_neighbour a (Some a y) w2) q)
                                      (nc (previous_neighbour a (Some a y) w2) q)
                                      b3
                                      (hi (previous_neighbour a (Some a y) w2) q))
                                    (λs.
                                      λi.
                                        carry
                                          (List (Cell a))
                                          lc
                                          (app
                                            (Cell a)
                                            (gaps a c1 p (Some a y))
                                            (span a m p y w2 q (add c2 s) d2))
                                          (span a m p y w2 q (add (add c2 c1) s) d2)
                                          (tie_left
                                            (Cell a)
                                            (gaps a c1 p (Some a y))
                                            (gaps a (add c2 s) p (Some a y))
                                            (app
                                              (Cell a)
                                              (body a m y w2)
                                              (gaps
                                                a
                                                d2
                                                (previous_neighbour a (Some a y) w2)
                                                q))
                                            (gaps a (add (add c2 c1) s) p (Some a y))
                                            (gaps_make
                                              a
                                              p
                                              (Some a y)
                                              (add c2 s)
                                              c1
                                              (add (add c2 c1) s)
                                              (shuffle c2 s c1)))
                                          (ab
                                            (gaps a c1 p (Some a y))
                                            (span a m p y w2 q (add c2 s) d2)
                                            t1
                                            (t2 s i))))
                            })
                          k
                    })
                  h
        };
      Cons x v2 ↦
        match w {
          Cons y w2 ↦
            λh. λk. join_long a f m quiet la lb lc na nb nc ab lo hi mid p x v2 y w2 q h k;
          Nil ↦
            λh.
              λk.
                carry
                  (List a)
                  (λz. reach a f m lc nc p (Cons a x z) q)
                  v2
                  (list_append a v2 (Nil a))
                  (sym
                    (List a)
                    (list_append a v2 (Nil a))
                    v2
                    ((proof right_unit for list_append) a v2))
                  (elim_trunc
                    (‖ Long
                      a
                      f
                      m
                      lc
                      (nc p (Some a x))
                      (nc (previous_neighbour a (Some a x) v2) q)
                      p
                      x
                      v2
                      q ‖)
                    (λs1.
                      match s1 {
                        MkLong c1 d1 b1 b2 t1 ↦
                          elim_trunc
                            (‖ Long
                              a
                              f
                              m
                              lc
                              (nc p (Some a x))
                              (nc (previous_neighbour a (Some a x) v2) q)
                              p
                              x
                              v2
                              q ‖)
                            (λs2.
                              match s2 {
                                MkShort c2 b3 t2 ↦
                                  trunc_intro
                                    (MkLong
                                      a
                                      f
                                      m
                                      lc
                                      (nc p (Some a x))
                                      (nc (previous_neighbour a (Some a x) v2) q)
                                      p
                                      x
                                      v2
                                      q
                                      c1
                                      (add c2 d1)
                                      ((proof trans for leq_nat)
                                        c1
                                        (na p (Some a x))
                                        (nc p (Some a x))
                                        b1
                                        (lo p (Some a x)))
                                      ((proof trans for leq_nat)
                                        (add c2 d1)
                                        (add
                                          (nb (previous_neighbour a (Some a x) v2) q)
                                          (na (previous_neighbour a (Some a x) v2) q))
                                        (nc (previous_neighbour a (Some a x) v2) q)
                                        (leq_nat_add_mono
                                          c2
                                          (nb (previous_neighbour a (Some a x) v2) q)
                                          d1
                                          (na (previous_neighbour a (Some a x) v2) q)
                                          b3
                                          b2)
                                        (all (previous_neighbour a (Some a x) v2) q))
                                      (λs.
                                        λi.
                                          carry
                                            (List (Cell a))
                                            lc
                                            (app
                                              (Cell a)
                                              (span a m p x v2 q (add c1 s) d1)
                                              (gaps
                                                a
                                                c2
                                                (previous_neighbour a (Some a x) v2)
                                                q))
                                            (span a m p x v2 q (add c1 s) (add c2 d1))
                                            (tie_right
                                              (Cell a)
                                              (gaps a (add c1 s) p (Some a x))
                                              (body a m x v2)
                                              (gaps a d1 (previous_neighbour a (Some a x) v2) q)
                                              (gaps a c2 (previous_neighbour a (Some a x) v2) q)
                                              (gaps
                                                a
                                                (add c2 d1)
                                                (previous_neighbour a (Some a x) v2)
                                                q)
                                              (gaps_add
                                                a
                                                (previous_neighbour a (Some a x) v2)
                                                q
                                                c2
                                                d1))
                                            (ab
                                              (span a m p x v2 q (add c1 s) d1)
                                              (gaps a c2 (previous_neighbour a (Some a x) v2) q)
                                              (t1 s i)
                                              t2)))
                              })
                            k
                      })
                    h)
        }
    }

fn singles (a : Type) (n : Nat) (p : Option a) (q : Option a) : List (List (Cell a)) =
  match n {
    Zero ↦ Nil (List (Cell a));
    Suc k ↦ Cons (List (Cell a)) (Cons (Cell a) (Gap a p q) (Nil (Cell a))) (singles a k p q)
  }

theorem singles_concat
      (a : Type) (n : Nat) (p : Option a) (q : Option a)
    : Equal (List (Cell a)) (list_concat (Cell a) (singles a n p q)) (gaps a n p q) =
  match n {
    Zero ↦ Proved;
    Suc k ↦
      cong
        (List (Cell a))
        (List (Cell a))
        (list_concat (Cell a) (singles a k p q))
        (gaps a k p q)
        (Cons (Cell a) (Gap a p q))
        (singles_concat a k p q)
  }

theorem singles_all
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (n : Nat)
      (p : Option a)
      (q : Option a)
    : list_all
        (List (Cell a))
        (lang a c has word (Sym (Probe c) (AnyGap c)))
        (singles a n p q) =
  match n {
    Zero ↦ Proved;
    Suc k ↦
      both
        (lang
          a
          c
          has
          word
          (Sym (Probe c) (AnyGap c))
          (Cons (Cell a) (Gap a p q) (Nil (Cell a))))
        (list_all
          (List (Cell a))
          (lang a c has word (Sym (Probe c) (AnyGap c)))
          (singles a k p q))
        (both
          (Equal Bool True True)
          (Equal (List (Cell a)) (Nil (Cell a)) (Nil (Cell a)))
          Proved
          Proved)
        (singles_all a c has word k p q)
  }

theorem atom_run
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (b : Probe c)
      (z : Cell a)
      (p : Option a)
      (q : Option a)
      (n : Nat)
      (h : Equal Bool (probe a c has word b z) True)
      (f : Bool)
    : idle f n
      → lang a c has word
        (atom c f b)
        (app (Cell a) (gaps a n p q) (Cons (Cell a) z (Nil (Cell a)))) =
  match f {
    False ↦
      λi.
        carry
          Nat
          (λk.
            lang
              a
              c
              has
              word
              (Sym (Probe c) b)
              (app (Cell a) (gaps a k p q) (Cons (Cell a) z (Nil (Cell a)))))
          Zero
          n
          (sym Nat n Zero (i Proved))
          (both
            (Equal Bool (probe a c has word b z) True)
            (Equal (List (Cell a)) (Nil (Cell a)) (Nil (Cell a)))
            h
            Proved);
    True ↦
      λi.
        trunc_intro
          (MkSplit
            (Cell a)
            (lang a c has word (Star (Probe c) (Sym (Probe c) (AnyGap c))))
            (lang a c has word (Sym (Probe c) b))
            (app (Cell a) (gaps a n p q) (Cons (Cell a) z (Nil (Cell a))))
            (gaps a n p q)
            (Cons (Cell a) z (Nil (Cell a)))
            Refl
            (trunc_intro
              (MkPieces
                (Cell a)
                (lang a c has word (Sym (Probe c) (AnyGap c)))
                (gaps a n p q)
                (singles a n p q)
                (singles_concat a n p q)
                (singles_all a c has word n p q)))
            (both
              (Equal Bool (probe a c has word b z) True)
              (Equal (List (Cell a)) (Nil (Cell a)) (Nil (Cell a)))
              h
              Proved))
  }

theorem tally_add
      (b : Bool) (k : Nat) (n : Nat)
    : Equal Nat (tally b (add k n)) (add k (tally b n)) =
  match b {
    True ↦ Refl;
    False ↦ Refl
  }

theorem need_append
      (a : Type)
      (word : a → Bool)
      (es : List Edge)
      (fs : List Edge)
      (p : Option a)
      (q : Option a)
    : Equal Nat
        (need a word (list_append Edge es fs) p q)
        (add (need a word fs p q) (need a word es p q)) =
  match es {
    Nil ↦ Refl;
    Cons e r ↦
      trans
        Nat
        (tally (edge_holds a word e p q) (need a word (list_append Edge r fs) p q))
        (tally (edge_holds a word e p q) (add (need a word fs p q) (need a word r p q)))
        (add (need a word fs p q) (tally (edge_holds a word e p q) (need a word r p q)))
        (cong
          Nat
          Nat
          (need a word (list_append Edge r fs) p q)
          (add (need a word fs p q) (need a word r p q))
          (tally (edge_holds a word e p q))
          (need_append a word r fs p q))
        (tally_add (edge_holds a word e p q) (need a word fs p q) (need a word r p q))
  }

theorem need_all
      (a : Type)
      (word : a → Bool)
      (es : List Edge)
      (fs : List Edge)
      (p : Option a)
      (q : Option a)
    : le
        (add (need a word fs p q) (need a word es p q))
        (need a word (list_append Edge es fs) p q) =
  carry
    Nat
    (λz. le (add (need a word fs p q) (need a word es p q)) z)
    (add (need a word fs p q) (need a word es p q))
    (need a word (list_append Edge es fs) p q)
    (sym
      Nat
      (need a word (list_append Edge es fs) p q)
      (add (need a word fs p q) (need a word es p q))
      (need_append a word es fs p q))
    ((proof refl for leq_nat) (add (need a word fs p q) (need a word es p q)))

theorem need_left
      (a : Type)
      (word : a → Bool)
      (es : List Edge)
      (fs : List Edge)
      (p : Option a)
      (q : Option a)
    : le (need a word es p q) (need a word (list_append Edge es fs) p q) =
  (proof trans for leq_nat)
    (need a word es p q)
    (add (need a word fs p q) (need a word es p q))
    (need a word (list_append Edge es fs) p q)
    (leq_nat_add_right_bound (need a word fs p q) (need a word es p q))
    (need_all a word es fs p q)

theorem need_right
      (a : Type)
      (word : a → Bool)
      (es : List Edge)
      (fs : List Edge)
      (p : Option a)
      (q : Option a)
    : le (need a word fs p q) (need a word (list_append Edge es fs) p q) =
  (proof trans for leq_nat)
    (need a word fs p q)
    (add (need a word fs p q) (need a word es p q))
    (need a word (list_append Edge es fs) p q)
    (leq_nat_add_left_bound (need a word fs p q) (need a word es p q))
    (need_all a word es fs p q)

theorem twice (i : Nat) (j : Nat) (n : Nat) : le i j → le (double j) n → le (double i) n =
  λh. λk. (proof trans for leq_nat) (double i) (double j) n (leq_nat_add_mono i j i j h h) k

theorem star_one (t : Type) (l : List t → Omega) (w : List t) : l w → (‖ Pieces t l w ‖) =
  λh.
    trunc_intro
      (MkPieces
        t
        l
        w
        (Cons (List t) w (Nil (List t)))
        ((proof right_unit for list_append) t w)
        (both (l w) (Equal Bool True True) h Proved))

theorem star_more
      (t : Type) (l : List t → Omega) (u : List t) (w : List t)
    : l u → (‖ Pieces t l w ‖) → (‖ Pieces t l (app t u w) ‖) =
  λh.
    λk.
      elim_trunc
        (‖ Pieces t l (app t u w) ‖)
        (λs.
          match s {
            MkPieces ws e all ↦
              trunc_intro
                (MkPieces
                  t
                  l
                  (app t u w)
                  (Cons (List t) u ws)
                  (cong (List t) (List t) (list_concat t ws) w (app t u) e)
                  (both (l u) (list_all (List t) l ws) h all))
          })
        k

fn star_of (a : Type) (l : List (Cell a) → Omega) (w : List (Cell a)) : Omega =
  ‖ Pieces (Cell a) l w ‖

theorem star_step
      (a : Type)
      (f : Bool)
      (m : Option a → Option a → Nat)
      (quiet : (x : a) → (y : a) → idle f (m (Some a x) (Some a y)))
      (l : List (Cell a) → Omega)
      (n : Option a → Option a → Nat)
      (mid : (p : Option a) → (q : Option a) → le (double (n p q)) (m p q))
      (p : Option a)
      (x : a)
      (v : List a)
      (q : Option a)
      (t : List a)
    : reach a f m l n p (Cons a x v) (next_neighbour a t q)
      → reach a f m (star_of a l) n (previous_neighbour a (Some a x) v) t q
      → reach a f m (star_of a l) n p (Cons a x (list_append a v t)) q =
  match t {
    Nil ↦
      λh.
        λk.
          carry
            (List a)
            (λz. reach a f m (star_of a l) n p (Cons a x z) q)
            v
            (list_append a v (Nil a))
            (sym (List a) (list_append a v (Nil a)) v ((proof right_unit for list_append) a v))
            (widen
              a
              f
              m
              l
              (star_of a l)
              n
              n
              (star_one (Cell a) l)
              (λp2. λq2. (proof refl for leq_nat) (n p2 q2))
              p
              (Cons a x v)
              q
              h);
    Cons y w ↦
      λh.
        λk.
          join_long
            a
            f
            m
            quiet
            l
            (star_of a l)
            (star_of a l)
            n
            n
            n
            (star_more (Cell a) l)
            (λp2. λq2. (proof refl for leq_nat) (n p2 q2))
            (λp2. λq2. (proof refl for leq_nat) (n p2 q2))
            mid
            p
            x
            v
            y
            w
            q
            h
            k
  }

theorem star_run
      (a : Type)
      (f : Bool)
      (m : Option a → Option a → Nat)
      (quiet : (x : a) → (y : a) → idle f (m (Some a x) (Some a y)))
      (l : List (Cell a) → Omega)
      (n : Option a → Option a → Nat)
      (mid : (p : Option a) → (q : Option a) → le (double (n p q)) (m p q))
      (g : Option a → List a → Option a → Omega)
      (ih : (p : Option a) → (u : List a) → (q : Option a) → g p u q → reach a f m l n p u q)
      (ws : List (List a))
    : (p : Option a)
      → (q : Option a)
      → repeat_chain a g p ws q
      → reach a f m (star_of a l) n p (list_concat a ws) q =
  match ws {
    Nil ↦
      λp.
        λq.
          λh.
            trunc_intro
              (MkShort
                a
                (star_of a l)
                (n p q)
                p
                q
                Zero
                Proved
                (trunc_intro
                  (MkPieces (Cell a) l (Nil (Cell a)) (Nil (List (Cell a))) Proved Proved)));
    Cons w r ↦
      match w {
        Nil ↦
          λp.
            λq.
              λh.
                use_and
                  (g p (Nil a) (next_neighbour a (list_concat a r) q))
                  (repeat_chain a g p r q)
                  (reach a f m (star_of a l) n p (list_concat a r) q)
                  h
                  (λh1. λh2. star_run a f m quiet l n mid g ih r p q h2);
        Cons x v ↦
          λp.
            λq.
              λh.
                use_and
                  (g p (Cons a x v) (next_neighbour a (list_concat a r) q))
                  (repeat_chain a g (previous_neighbour a (Some a x) v) r q)
                  (reach
                    a
                    f
                    m
                    (star_of a l)
                    n
                    p
                    (Cons a x (list_append a v (list_concat a r)))
                    q)
                  h
                  (λh1.
                    λh2.
                      star_step
                        a
                        f
                        m
                        quiet
                        l
                        n
                        mid
                        p
                        x
                        v
                        q
                        (list_concat a r)
                        (ih p (Cons a x v) (next_neighbour a (list_concat a r) q) h1)
                        (star_run
                          a
                          f
                          m
                          quiet
                          l
                          n
                          mid
                          g
                          ih
                          r
                          (previous_neighbour a (Some a x) v)
                          q
                          h2))
      }
  }

theorem cat_lang
      (t : Type) (l : List t → Omega) (k : List t → Omega) (u : List t) (w : List t)
    : l u → k w → (‖ Split t l k (app t u w) ‖) =
  λh1. λh2. trunc_intro (MkSplit t l k (app t u w) u w Refl h1 h2)

theorem one_need (b : Bool) : Equal Bool b True → le (Suc Zero) (tally b Zero) =
  match b {
    True ↦ λh. Proved;
    False ↦ λh. absurd h
  }

theorem complete
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (f : Bool)
      (m : Option a → Option a → Nat)
      (quiet : (x : a) → (y : a) → idle f (m (Some a x) (Some a y)))
      (r : Regex (Item c))
    : ((p : Option a) → (q : Option a) → le (double (need a word (edges c r) p q)) (m p q))
      → (p : Option a)
      → (u : List a)
      → (q : Option a)
      → found_lang a c has word r p u q
      → reach a f m (lang a c has word (compiled c f r)) (need a word (edges c r)) p u q =
  match r {
    Fail ↦ λbig. λp. λu. λq. λh. absurd h;
    Eps ↦
      λbig.
        λp.
          λu.
            λq.
              λh.
                carry
                  (List a)
                  (λz.
                    reach
                      a
                      f
                      m
                      (lang a c has word (Eps (Probe c)))
                      (need a word (Nil Edge))
                      p
                      z
                      q)
                  (Nil a)
                  u
                  (sym (List a) u (Nil a) h)
                  (trunc_intro
                    (MkShort
                      a
                      (lang a c has word (Eps (Probe c)))
                      Zero
                      p
                      q
                      Zero
                      Proved
                      Proved));
    Sym i ↦
      match i {
        Take s ↦
          λbig.
            λp.
              λu.
                λq.
                  match u {
                    Nil ↦ λh. absurd h;
                    Cons x v ↦
                      λh.
                        use_and
                          (Equal Bool (has s x) True)
                          (Equal (List a) v (Nil a))
                          (reach
                            a
                            f
                            m
                            (lang a c has word (atom c f (Eat c s)))
                            (need a word (Nil Edge))
                            p
                            (Cons a x v)
                            q)
                          h
                          (λh1.
                            λe.
                              carry
                                (List a)
                                (λz.
                                  reach
                                    a
                                    f
                                    m
                                    (lang a c has word (atom c f (Eat c s)))
                                    (need a word (Nil Edge))
                                    p
                                    (Cons a x z)
                                    q)
                                (Nil a)
                                v
                                (sym (List a) v (Nil a) e)
                                (trunc_intro
                                  (MkLong
                                    a
                                    f
                                    m
                                    (lang a c has word (atom c f (Eat c s)))
                                    Zero
                                    Zero
                                    p
                                    x
                                    (Nil a)
                                    q
                                    Zero
                                    Zero
                                    Proved
                                    Proved
                                    (λk.
                                      λj.
                                        atom_run
                                          a
                                          c
                                          has
                                          word
                                          (Eat c s)
                                          (Put a x)
                                          p
                                          (Some a x)
                                          (add Zero k)
                                          h1
                                          f
                                          (λe2.
                                            trans
                                              Nat
                                              (add Zero k)
                                              k
                                              Zero
                                              ((proof zero_l for add) k)
                                              (j e2))))))
                  };
        At g ↦
          λbig.
            λp.
              λu.
                λq.
                  λh.
                    use_and
                      (Equal Bool (edge_holds a word g p q) True)
                      (Equal (List a) u (Nil a))
                      (reach
                        a
                        f
                        m
                        (lang a c has word (atom c f (Look c g)))
                        (need a word (Cons Edge g (Nil Edge)))
                        p
                        u
                        q)
                      h
                      (λh1.
                        λe.
                          carry
                            (List a)
                            (λz.
                              reach
                                a
                                f
                                m
                                (lang a c has word (atom c f (Look c g)))
                                (need a word (Cons Edge g (Nil Edge)))
                                p
                                z
                                q)
                            (Nil a)
                            u
                            (sym (List a) u (Nil a) e)
                            (trunc_intro
                              (MkShort
                                a
                                (lang a c has word (atom c f (Look c g)))
                                (need a word (Cons Edge g (Nil Edge)) p q)
                                p
                                q
                                (Suc Zero)
                                (one_need (edge_holds a word g p q) h1)
                                (atom_run
                                  a
                                  c
                                  has
                                  word
                                  (Look c g)
                                  (Gap a p q)
                                  p
                                  q
                                  Zero
                                  h1
                                  f
                                  (λe2. Proved)))))
      };
    Alt l k ↦
      λbig.
        λp.
          λu.
            λq.
              λh.
                let goal : Omega =
                  reach
                    a
                    f
                    m
                    (lang a c has word (compiled c f (Alt (Item c) l k)))
                    (need a word (edges c (Alt (Item c) l k)))
                    p
                    u
                    q
                in
                  use_or
                    (found_lang a c has word l p u q)
                    (found_lang a c has word k p u q)
                    goal
                    h
                    (λh1.
                      widen
                        a
                        f
                        m
                        (lang a c has word (compiled c f l))
                        (lang a c has word (compiled c f (Alt (Item c) l k)))
                        (need a word (edges c l))
                        (need a word (edges c (Alt (Item c) l k)))
                        (λw.
                          λt.
                            trunc_intro
                              (Inl
                                (lang a c has word (compiled c f l) w)
                                (lang a c has word (compiled c f k) w)
                                t))
                        (need_left a word (edges c l) (edges c k))
                        p
                        u
                        q
                        (complete
                          a
                          c
                          has
                          word
                          f
                          m
                          quiet
                          l
                          (λp2.
                            λq2.
                              twice
                                (need a word (edges c l) p2 q2)
                                (need a word (edges c (Alt (Item c) l k)) p2 q2)
                                (m p2 q2)
                                (need_left a word (edges c l) (edges c k) p2 q2)
                                (big p2 q2))
                          p
                          u
                          q
                          h1))
                    (λh1.
                      widen
                        a
                        f
                        m
                        (lang a c has word (compiled c f k))
                        (lang a c has word (compiled c f (Alt (Item c) l k)))
                        (need a word (edges c k))
                        (need a word (edges c (Alt (Item c) l k)))
                        (λw.
                          λt.
                            trunc_intro
                              (Inr
                                (lang a c has word (compiled c f l) w)
                                (lang a c has word (compiled c f k) w)
                                t))
                        (need_right a word (edges c l) (edges c k))
                        p
                        u
                        q
                        (complete
                          a
                          c
                          has
                          word
                          f
                          m
                          quiet
                          k
                          (λp2.
                            λq2.
                              twice
                                (need a word (edges c k) p2 q2)
                                (need a word (edges c (Alt (Item c) l k)) p2 q2)
                                (m p2 q2)
                                (need_right a word (edges c l) (edges c k) p2 q2)
                                (big p2 q2))
                          p
                          u
                          q
                          h1));
    Cat l k ↦
      λbig.
        λp.
          λu.
            λq.
              λh.
                let
                  nl : (Option a → Option a → Nat) = need a word (edges c l);
                  nk : (Option a → Option a → Nat) = need a word (edges c k);
                  nc : (Option a → Option a → Nat) = need a word (edges c (Cat (Item c) l k));
                  ll : (List (Cell a) → Omega) = lang a c has word (compiled c f l);
                  lk : (List (Cell a) → Omega) = lang a c has word (compiled c f k);
                  lc : (List (Cell a) → Omega) =
                    lang a c has word (compiled c f (Cat (Item c) l k))
                in
                  elim_trunc
                    (reach a f m lc nc p u q)
                    (λs.
                      match s {
                        MkJoined v w e hv hw ↦
                          carry
                            (List a)
                            (λz. reach a f m lc nc p z q)
                            (list_append a v w)
                            u
                            e
                            (join
                              a
                              f
                              m
                              quiet
                              ll
                              lk
                              lc
                              nl
                              nk
                              nc
                              (cat_lang (Cell a) ll lk)
                              (need_all a word (edges c l) (edges c k))
                              (λp2.
                                λq2.
                                  (proof trans for leq_nat)
                                    (add (nk p2 q2) (nl p2 q2))
                                    (nc p2 q2)
                                    (m p2 q2)
                                    (need_all a word (edges c l) (edges c k) p2 q2)
                                    ((proof trans for leq_nat)
                                      (nc p2 q2)
                                      (double (nc p2 q2))
                                      (m p2 q2)
                                      (leq_nat_add_left_bound (nc p2 q2) (nc p2 q2))
                                      (big p2 q2)))
                              p
                              v
                              w
                              q
                              (complete
                                a
                                c
                                has
                                word
                                f
                                m
                                quiet
                                l
                                (λp2.
                                  λq2.
                                    twice
                                      (nl p2 q2)
                                      (nc p2 q2)
                                      (m p2 q2)
                                      (need_left a word (edges c l) (edges c k) p2 q2)
                                      (big p2 q2))
                                p
                                v
                                (next_neighbour a w q)
                                hv)
                              (complete
                                a
                                c
                                has
                                word
                                f
                                m
                                quiet
                                k
                                (λp2.
                                  λq2.
                                    twice
                                      (nk p2 q2)
                                      (nc p2 q2)
                                      (m p2 q2)
                                      (need_right a word (edges c l) (edges c k) p2 q2)
                                      (big p2 q2))
                                (previous_neighbour a p v)
                                w
                                q
                                hw))
                      })
                    h;
    Star l ↦
      λbig.
        λp.
          λu.
            λq.
              λh.
                elim_trunc
                  (reach
                    a
                    f
                    m
                    (lang a c has word (compiled c f (Star (Item c) l)))
                    (need a word (edges c l))
                    p
                    u
                    q)
                  (λs.
                    match s {
                      MkRepeated ws e ch ↦
                        carry
                          (List a)
                          (λz.
                            reach
                              a
                              f
                              m
                              (lang a c has word (compiled c f (Star (Item c) l)))
                              (need a word (edges c l))
                              p
                              z
                              q)
                          (list_concat a ws)
                          u
                          e
                          (star_run
                            a
                            f
                            m
                            quiet
                            (lang a c has word (compiled c f l))
                            (need a word (edges c l))
                            big
                            (found_lang a c has word l)
                            (complete a c has word f m quiet l big)
                            ws
                            p
                            q
                            ch)
                    })
                  h
  }

theorem quiet_need
      (a : Type) (word : a → Bool) (es : List Edge) (x : a) (y : a)
    : Equal Bool (any_inner es) False → Equal Nat (need a word es (Some a x) (Some a y)) Zero =
  match es {
    Nil ↦ λh. Proved;
    Cons e r ↦
      match e {
        LineStart ↦ λh. quiet_need a word r x y h;
        LineEnd ↦ λh. quiet_need a word r x y h;
        WordStart ↦ λh. absurd h;
        WordEnd ↦ λh. absurd h;
        WordEdge ↦ λh. absurd h;
        NotWordEdge ↦ λh. absurd h
      }
  }

fn rest_cells (a : Type) (m : Option a → Option a → Nat) (w : List a) : List (Cell a) =
  match w {
    Nil ↦ Nil (Cell a);
    Cons x r ↦ Cons (Cell a) (Put a x) (cells a m (Some a x) r)
  }

theorem cells_head
      (a : Type) (m : Option a → Option a → Nat) (p : Option a) (w : List a)
    : Equal
        (List (Cell a))
        (app
          (Cell a)
          (gaps a (m p (next_neighbour a w (None a))) p (next_neighbour a w (None a)))
          (rest_cells a m w))
        (cells a m p w) =
  match w {
    Nil ↦ (proof right_unit for list_append) (Cell a) (gaps a (m p (None a)) p (None a));
    Cons x r ↦ Refl
  }

theorem cells_append
      (a : Type) (m : Option a → Option a → Nat) (u : List a)
    : (p : Option a)
      → (w : List a)
      → Equal
        (List (Cell a))
        (app (Cell a) (front a m p u) (cells a m (previous_neighbour a p u) w))
        (cells a m p (list_append a u w)) =
  match u {
    Nil ↦ λp. λw. Refl;
    Cons x r ↦
      λp.
        λw.
          trans
            (List (Cell a))
            (app
              (Cell a)
              (front a m p (Cons a x r))
              (cells a m (previous_neighbour a (Some a x) r) w))
            (app
              (Cell a)
              (gaps a (m p (Some a x)) p (Some a x))
              (app (Cell a) (body a m x r) (cells a m (previous_neighbour a (Some a x) r) w)))
            (cells a m p (list_append a (Cons a x r) w))
            ((proof assoc for list_append)
              (Cell a)
              (gaps a (m p (Some a x)) p (Some a x))
              (body a m x r)
              (cells a m (previous_neighbour a (Some a x) r) w))
            (cong
              (List (Cell a))
              (List (Cell a))
              (app
                (Cell a)
                (front a m (Some a x) r)
                (cells a m (previous_neighbour a (Some a x) r) w))
              (cells a m (Some a x) (list_append a r w))
              (λz.
                app (Cell a) (gaps a (m p (Some a x)) p (Some a x)) (Cons (Cell a) (Put a x) z))
              (cells_append a m r (Some a x) w))
  }

theorem spare (i : Nat) (n : Nat) : le i n → Equal Nat (add (sub n i) i) n =
  (proof add_cancel for sub) i n

theorem front_bytes
      (a : Type) (m : Option a → Option a → Nat) (u : List a)
    : (p : Option a) → Equal (List a) (bytes a (front a m p u)) u =
  match u {
    Nil ↦ λp. Proved;
    Cons x r ↦
      λp.
        trans
          (List a)
          (bytes a (front a m p (Cons a x r)))
          (Cons a x (bytes a (front a m (Some a x) r)))
          (Cons a x r)
          (gaps_bytes a p (Some a x) (m p (Some a x)) (body a m x r))
          (cong
            (List a)
            (List a)
            (bytes a (front a m (Some a x) r))
            r
            (Cons a x)
            (front_bytes a m r (Some a x)))
  }

theorem span_bytes
      (a : Type)
      (m : Option a → Option a → Nat)
      (p : Option a)
      (x : a)
      (r : List a)
      (q : Option a)
      (i : Nat)
      (j : Nat)
    : Equal (List a) (bytes a (span a m p x r q i j)) (Cons a x r) =
  let
    t : Type = Cell a;
    head : List t = body a m x r;
    end : List t = gaps a j (previous_neighbour a (Some a x) r) q;
    tail : List t = app t head end
  in
    trans
      (List a)
      (bytes a (span a m p x r q i j))
      (bytes a tail)
      (Cons a x r)
      (gaps_bytes a p (Some a x) i tail)
      (trans
        (List a)
        (bytes a tail)
        (app a (bytes a head) (bytes a end))
        (Cons a x r)
        (bytes_append a head end)
        (trans
          (List a)
          (app a (bytes a head) (bytes a end))
          (bytes a head)
          (Cons a x r)
          (trans
            (List a)
            (app a (bytes a head) (bytes a end))
            (app a (bytes a head) (Nil a))
            (bytes a head)
            (cong
              (List a)
              (List a)
              (bytes a end)
              (Nil a)
              (app a (bytes a head))
              (only_gaps a (previous_neighbour a (Some a x) r) q j))
            ((proof right_unit for list_append) a (bytes a head)))
          (cong
            (List a)
            (List a)
            (bytes a (front a m (Some a x) r))
            r
            (Cons a x)
            (front_bytes a m r (Some a x)))))

data CellCut
      (a : Type)
      (m : Option a → Option a → Nat)
      (l : List (Cell a) → Omega)
      (p : Option a)
      (u : List a)
      (v : List a)
    : Type
    where {
  MkCellCut :
    (i : Nat)
    → (found : List (Cell a))
    → (after : List (Cell a))
    → Equal
      (List (Cell a))
      (app
        (Cell a)
        (gaps a i p (next_neighbour a (app a u v) (None a)))
        (app (Cell a) found after))
      (cells a m p (app a u v))
    → Equal (List a) (bytes a found) u
    → l found
    → CellCut a m l p u v
}

fn cell_cut
      (a : Type)
      (m : Option a → Option a → Nat)
      (l : List (Cell a) → Omega)
      (p : Option a)
      (u : List a)
      (v : List a)
    : Omega =
  ‖ CellCut a m l p u v ‖

theorem inside_cut
      (a : Type)
      (f : Bool)
      (m : Option a → Option a → Nat)
      (l : List (Cell a) → Omega)
      (n : Option a → Option a → Nat)
      (big : (p : Option a) → (q : Option a) → le (n p q) (m p q))
      (p : Option a)
      (u : List a)
      (w : List a)
    : reach a f m l n p u (next_neighbour a w (None a)) → cell_cut a m l p u w =
  match u {
    Nil ↦
      λh.
        elim_trunc
          (cell_cut a m l p (Nil a) w)
          (λs.
            match s {
              MkShort c b t ↦
                let
                  q : Option a = next_neighbour a w (None a);
                  d : Nat = sub (m p q) c
                in
                  trunc_intro
                    (MkCellCut
                      a
                      m
                      l
                      p
                      (Nil a)
                      w
                      Zero
                      (gaps a c p q)
                      (app (Cell a) (gaps a d p q) (rest_cells a m w))
                      (trans
                        (List (Cell a))
                        (app
                          (Cell a)
                          (gaps a c p q)
                          (app (Cell a) (gaps a d p q) (rest_cells a m w)))
                        (app (Cell a) (gaps a (m p q) p q) (rest_cells a m w))
                        (cells a m p w)
                        (tie_left
                          (Cell a)
                          (gaps a c p q)
                          (gaps a d p q)
                          (rest_cells a m w)
                          (gaps a (m p q) p q)
                          (gaps_make
                            a
                            p
                            q
                            d
                            c
                            (m p q)
                            (spare
                              c
                              (m p q)
                              ((proof trans for leq_nat) c (n p q) (m p q) b (big p q)))))
                        (cells_head a m p w))
                      (only_gaps a p q c)
                      t)
            })
          h;
    Cons x r ↦
      λh.
        elim_trunc
          (cell_cut a m l p (Cons a x r) w)
          (λs.
            match s {
              MkLong c d b1 b2 t ↦
                let
                  q : Option a = next_neighbour a w (None a);
                  z : Option a = previous_neighbour a (Some a x) r;
                  i : Nat = sub (m p (Some a x)) c;
                  j : Nat = sub (m z q) d;
                  g : List (Cell a) = gaps a c p (Some a x);
                  tail : List (Cell a) = app (Cell a) (gaps a j z q) (rest_cells a m w);
                  ends : Equal
                    (List (Cell a))
                    (app (Cell a) (gaps a d z q) tail)
                    (cells a m z w) =
                    trans
                      (List (Cell a))
                      (app (Cell a) (gaps a d z q) tail)
                      (app (Cell a) (gaps a (m z q) z q) (rest_cells a m w))
                      (cells a m z w)
                      (tie_left
                        (Cell a)
                        (gaps a d z q)
                        (gaps a j z q)
                        (rest_cells a m w)
                        (gaps a (m z q) z q)
                        (gaps_make
                          a
                          z
                          q
                          j
                          d
                          (m z q)
                          (spare
                            d
                            (m z q)
                            ((proof trans for leq_nat) d (n z q) (m z q) b2 (big z q)))))
                      (cells_head a m z w);
                  total : Equal Nat (add c i) (m p (Some a x)) =
                    trans
                      Nat
                      (add c i)
                      (add i c)
                      (m p (Some a x))
                      ((proof comm for add) c i)
                      (spare
                        c
                        (m p (Some a x))
                        ((proof trans for leq_nat)
                          c
                          (n p (Some a x))
                          (m p (Some a x))
                          b1
                          (big p (Some a x))))
                in
                  trunc_intro
                    (MkCellCut
                      a
                      m
                      l
                      p
                      (Cons a x r)
                      w
                      i
                      (span a m p x r q c d)
                      tail
                      (trans
                        (List (Cell a))
                        (app
                          (Cell a)
                          (gaps a i p (Some a x))
                          (app (Cell a) (span a m p x r q c d) tail))
                        (app
                          (Cell a)
                          (gaps a i p (Some a x))
                          (app (Cell a) g (app (Cell a) (body a m x r) (cells a m z w))))
                        (cells a m p (Cons a x (list_append a r w)))
                        (cong
                          (List (Cell a))
                          (List (Cell a))
                          (app (Cell a) (span a m p x r q c d) tail)
                          (app (Cell a) g (app (Cell a) (body a m x r) (cells a m z w)))
                          (app (Cell a) (gaps a i p (Some a x)))
                          (tie_right
                            (Cell a)
                            g
                            (body a m x r)
                            (gaps a d z q)
                            tail
                            (cells a m z w)
                            ends))
                        (trans
                          (List (Cell a))
                          (app
                            (Cell a)
                            (gaps a i p (Some a x))
                            (app (Cell a) g (app (Cell a) (body a m x r) (cells a m z w))))
                          (app
                            (Cell a)
                            (gaps a (m p (Some a x)) p (Some a x))
                            (app (Cell a) (body a m x r) (cells a m z w)))
                          (cells a m p (Cons a x (list_append a r w)))
                          (tie_left
                            (Cell a)
                            (gaps a i p (Some a x))
                            g
                            (app (Cell a) (body a m x r) (cells a m z w))
                            (gaps a (m p (Some a x)) p (Some a x))
                            (gaps_make a p (Some a x) c i (m p (Some a x)) total))
                          (cong
                            (List (Cell a))
                            (List (Cell a))
                            (app (Cell a) (front a m (Some a x) r) (cells a m z w))
                            (cells a m (Some a x) (list_append a r w))
                            (λk.
                              app
                                (Cell a)
                                (gaps a (m p (Some a x)) p (Some a x))
                                (Cons (Cell a) (Put a x) k))
                            (cells_append a m r (Some a x) w))))
                      (span_bytes a m p x r q c d)
                      (t Zero (λe. Proved)))
            })
          h
  }

theorem inside
      (a : Type)
      (f : Bool)
      (m : Option a → Option a → Nat)
      (l : List (Cell a) → Omega)
      (n : Option a → Option a → Nat)
      (big : (p : Option a) → (q : Option a) → le (n p q) (m p q))
      (p : Option a)
      (u : List a)
      (w : List a)
    : reach a f m l n p u (next_neighbour a w (None a))
      → (‖ Infix (Cell a) l (cells a m p (list_append a u w)) ‖) =
  λh.
    elim_trunc
      (‖ Infix (Cell a) l (cells a m p (app a u w)) ‖)
      (λk.
        match k {
          MkCellCut i found after split size cert ↦
            trunc_intro
              (MkInfix
                (Cell a)
                l
                (cells a m p (app a u w))
                (gaps a i p (next_neighbour a (app a u w) (None a)))
                found
                after
                split
                cert)
        })
      (inside_cut a f m l n big p u w h)

theorem push_front
      (t : Type) (l : List t → Omega) (g : List t) (w : List t) (k : List t)
    : Equal (List t) (app t g w) k → (‖ Infix t l w ‖) → (‖ Infix t l k ‖) =
  λe.
    λh.
      elim_trunc
        (‖ Infix t l k ‖)
        (λs.
          match s {
            MkInfix b u v e2 hu ↦
              trunc_intro
                (MkInfix
                  t
                  l
                  k
                  (app t g b)
                  u
                  v
                  (trans
                    (List t)
                    (app t (app t g b) (app t u v))
                    (app t g (app t b (app t u v)))
                    k
                    ((proof assoc for list_append) t g b (app t u v))
                    (trans
                      (List t)
                      (app t g (app t b (app t u v)))
                      (app t g w)
                      k
                      (cong (List t) (List t) (app t b (app t u v)) w (app t g) e2)
                      e))
                  hu)
          })
        h

theorem search_line_complete
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (line : List a)
    : (‖ Occurrence a (found_lang a c has word r) line ‖)
      → Equal Bool (search_line a c has word r line) True =
  λh.
    let
      es : List Edge = edges c r;
      f : Bool = any_inner es;
      m : (Option a → Option a → Nat) = copies a word es;
      l : (List (Cell a) → Omega) = lang a c has word (compiled c f r)
    in
      regex_search_complete
        (Cell a)
        (Probe c)
        (probe a c has word)
        (compiled c f r)
        (cells a m (None a) line)
        (elim_trunc
          (‖ Infix (Cell a) l (cells a m (None a) line) ‖)
          (λs.
            match s {
              MkOccurrence b u v e hu ↦
                let p : Option a =
                  previous_neighbour a (None a) b
                in
                  push_front
                    (Cell a)
                    l
                    (front a m (None a) b)
                    (cells a m p (list_append a u v))
                    (cells a m (None a) line)
                    (trans
                      (List (Cell a))
                      (app (Cell a) (front a m (None a) b) (cells a m p (list_append a u v)))
                      (cells a m (None a) (list_append a b (list_append a u v)))
                      (cells a m (None a) line)
                      (cells_append a m b (None a) (list_append a u v))
                      (cong
                        (List a)
                        (List (Cell a))
                        (list_append a b (list_append a u v))
                        line
                        (cells a m (None a))
                        e))
                    (inside
                      a
                      f
                      m
                      l
                      (need a word es)
                      (λp2.
                        λq2.
                          leq_nat_add_left_bound (need a word es p2 q2) (need a word es p2 q2))
                      p
                      u
                      v
                      (complete
                        a
                        c
                        has
                        word
                        f
                        m
                        (λx.
                          λy.
                            λz.
                              cong
                                Nat
                                Nat
                                (need a word es (Some a x) (Some a y))
                                Zero
                                double
                                (quiet_need a word es x y z))
                        r
                        (λp2. λq2. (proof refl for leq_nat) (double (need a word es p2 q2)))
                        p
                        u
                        (next_neighbour a v (None a))
                        hu))
            })
          h)

pub theorem basic_regex_search_sound
      (r : Regex (Item ByteClass)) (w : List UInt8)
    : Equal Bool (basic_regex_search r w) True
      → ‖ Occurrence UInt8 (found_lang UInt8 ByteClass accepts_byte word_byte r) w ‖ =
  search_line_sound UInt8 ByteClass accepts_byte word_byte r w

pub theorem basic_regex_search_complete
      (r : Regex (Item ByteClass)) (w : List UInt8)
    : ‖ Occurrence UInt8 (found_lang UInt8 ByteClass accepts_byte word_byte r) w ‖
      → Equal Bool (basic_regex_search r w) True =
  search_line_complete UInt8 ByteClass accepts_byte word_byte r w
```

### Byte spans

At one start, an accepted padded prefix erases to a byte match, and the
cell cut for a byte match supplies an accepted padded prefix. Counting
consuming cells preserves prefix order. The first-span scan then compares
the chosen boundary with each witnessed alternative, using the length
comparison only when the boundaries agree.

```ken
data HereAt
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (p : Option a)
      (rest : List a)
      (n : Nat)
    : Type
    where {
  MkHereAt :
    (u : List a)
    → (v : List a)
    → Equal (List a) (app a u v) rest
    → Equal Nat (length a u) n
    → l p u (next_neighbour a v (None a))
    → HereAt a l p rest n
}

fn here
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (p : Option a)
      (rest : List a)
      (n : Nat)
    : Omega =
  ‖ HereAt a l p rest n ‖

theorem here_intro
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (p : Option a)
      (rest : List a)
      (n : Nat)
      (u : List a)
      (v : List a)
    : Equal (List a) (app a u v) rest
      → Equal Nat (length a u) n
      → l p u (next_neighbour a v (None a))
      → here a l p rest n =
  λeq. λsize. λmember. trunc_intro (MkHereAt a l p rest n u v eq size member)

theorem puts_prefix
      (a : Type) (u : List (Cell a))
    : (v : List (Cell a))
      → Equal Nat (puts a (length (Cell a) u) (app (Cell a) u v)) (length a (bytes a u)) =
  match u {
    Nil ↦ λv. Proved;
    Cons z rest ↦
      match z {
        Gap _ _ ↦ puts_prefix a rest;
        Put x ↦
          λv.
            cong
              Nat
              Nat
              (puts a (length (Cell a) rest) (app (Cell a) rest v))
              (length a (bytes a rest))
              Suc
              (puts_prefix a rest v)
      }
  }

theorem puts_nil (a : Type) (i : Nat) : Equal Nat (puts a i (Nil (Cell a))) Zero =
  match i {
    Zero ↦ Proved;
    Suc j ↦ Proved
  }

theorem put_order
      (a : Type) (u : List (Cell a)) (i : Nat)
    : (k : Nat) → le i k → le (puts a i u) (puts a k u) =
  match u {
    Nil ↦
      λk.
        λh.
          carry
            Nat
            (le (puts a i (Nil (Cell a))))
            Zero
            (puts a k (Nil (Cell a)))
            (sym Nat (puts a k (Nil (Cell a))) Zero (puts_nil a k))
            (carry
              Nat
              (λn. le n Zero)
              Zero
              (puts a i (Nil (Cell a)))
              (sym Nat (puts a i (Nil (Cell a))) Zero (puts_nil a i))
              Proved);
    Cons z rest ↦
      match i {
        Zero ↦ λk. λh. Proved;
        Suc j ↦
          λk.
            match k {
              Zero ↦ λh. absurd h;
              Suc m ↦
                match z {
                  Gap _ _ ↦ λh. put_order a rest j m h;
                  Put _ ↦ λh. put_order a rest j m h
                }
            }
      }
  }

const gap_star (c : Type) : Regex (Probe c) = Star (Probe c) (Sym (Probe c) (AnyGap c))

fn padded (c : Type) (f : Bool) (r : Regex (Item c)) : Regex (Probe c) =
  Cat (Probe c) (gap_star c) (compiled c f r)

theorem gap_star_bytes
      (a : Type) (c : Type) (has : c → a → Bool) (word : a → Bool) (w : List (Cell a))
    : lang a c has word (gap_star c) w → Equal (List a) (bytes a w) (Nil a) =
  λh.
    elim_trunc
      (Equal (List a) (bytes a w) (Nil a))
      (λs.
        match s {
          MkPieces ws eq all ↦
            carry
              (List (Cell a))
              (λu. Equal (List a) (bytes a u) (Nil a))
              (list_concat (Cell a) ws)
              w
              eq
              (skipped a c has word ws all)
        })
      h

theorem padded_split_sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (f : Bool)
      (r : Regex (Item c))
      (p : Option a)
      (q : Option a)
      (g : List (Cell a))
      (u : List (Cell a))
    : fair a p (app (Cell a) g u) q
      → lang a c has word (gap_star c) g
      → lang a c has word (compiled c f r) u
      → found_lang a c has word r p (bytes a (app (Cell a) g u)) q =
  λok.
    λhg.
      λhu.
        let
          l : Option a → List a → Option a → Omega = found_lang a c has word r;
          e : Equal (List a) (bytes a g) (Nil a) = gap_star_bytes a c has word g hg;
          p2 : Option a = previous_neighbour a p (bytes a g);
          ep : Equal (Option a) p2 p =
            cong (List a) (Option a) (bytes a g) (Nil a) (previous_neighbour a p) e;
          eq : Equal (List a) (bytes a (app (Cell a) g u)) (bytes a u) =
            trans
              (List a)
              (bytes a (app (Cell a) g u))
              (app a (bytes a g) (bytes a u))
              (bytes a u)
              (bytes_append a g u)
              (cong (List a) (List a) (bytes a g) (Nil a) (λw. app a w (bytes a u)) e)
        in
          use_and
            (fair a p g (next_neighbour a (bytes a u) q))
            (fair a p2 u q)
            (l p (bytes a (app (Cell a) g u)) q)
            (fair_split a g u p q ok)
            (λunused.
              λfit.
                carry
                  (List a)
                  (λw. l p w q)
                  (bytes a u)
                  (bytes a (app (Cell a) g u))
                  (sym (List a) (bytes a (app (Cell a) g u)) (bytes a u) eq)
                  (carry
                    (Option a)
                    (λv. l v (bytes a u) q)
                    p2
                    p
                    ep
                    (sound a c has word f r u p2 q fit hu)))

theorem padded_sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (f : Bool)
      (r : Regex (Item c))
      (p : Option a)
      (q : Option a)
      (w : List (Cell a))
    : fair a p w q
      → lang a c has word (padded c f r) w
      → found_lang a c has word r p (bytes a w) q =
  λok.
    λh.
      let l : List (Cell a) → Omega =
        λu. found_lang a c has word r p (bytes a u) q
      in
        elim_trunc
          (l w)
          (λs.
            match s {
              MkSplit g u eq hg hu ↦
                carry
                  (List (Cell a))
                  l
                  (app (Cell a) g u)
                  w
                  eq
                  (padded_split_sound
                    a
                    c
                    has
                    word
                    f
                    r
                    p
                    q
                    g
                    u
                    (carry
                      (List (Cell a))
                      (λt. fair a p t q)
                      w
                      (app (Cell a) g u)
                      (sym (List (Cell a)) (app (Cell a) g u) w eq)
                      ok)
                    hg
                    hu)
            })
          h

theorem here_from_cut
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (p : Option a)
      (rest : List a)
      (u : List (Cell a))
      (v : List (Cell a))
    : Equal (List (Cell a)) (app (Cell a) u v) (cells a (copies a word (edges c r)) p rest)
      → lang a c has word (padded c (any_inner (edges c r)) r) u
      → here a (found_lang a c has word r) p rest (length a (bytes a u)) =
  λeq.
    λhu.
      let
        t : Type = Cell a;
        m : Option a → Option a → Nat = copies a word (edges c r);
        w : List t = cells a m p rest;
        l : Option a → List a → Option a → Omega = found_lang a c has word r;
        q : Option a = next_neighbour a (bytes a v) (None a);
        whole : List t = app t u v
      in
        use_and
          (fair a p u q)
          (fair a (previous_neighbour a p (bytes a u)) v (None a))
          (here a l p rest (length a (bytes a u)))
          (fair_split
            a
            u
            v
            p
            (None a)
            (carry
              (List t)
              (λz. fair a p z (None a))
              w
              whole
              (sym (List t) whole w eq)
              (fair_cells a m rest p)))
          (λfit.
            λunused.
              here_intro
                a
                l
                p
                rest
                (length a (bytes a u))
                (bytes a u)
                (bytes a v)
                (trans
                  (List a)
                  (app a (bytes a u) (bytes a v))
                  (bytes a whole)
                  rest
                  (sym
                    (List a)
                    (bytes a whole)
                    (app a (bytes a u) (bytes a v))
                    (bytes_append a u v))
                  (trans
                    (List a)
                    (bytes a whole)
                    (bytes a w)
                    rest
                    (cong (List t) (List a) whole w (bytes a) eq)
                    (cells_bytes a m rest p)))
                Refl
                (padded_sound a c has word (any_inner (edges c r)) r p q u fit hu))

theorem cut_puts
      (a : Type) (u : List (Cell a)) (v : List (Cell a)) (w : List (Cell a)) (k : Nat)
    : Equal (List (Cell a)) (app (Cell a) u v) w
      → Equal Nat (length (Cell a) u) k
      → Equal Nat (length a (bytes a u)) (puts a k w) =
  λeq.
    λsize.
      let
        t : Type = Cell a;
        j : Nat = length t u;
        start : Nat = length a (bytes a u);
        whole : List t = app t u v
      in
        trans
          Nat
          start
          (puts a j whole)
          (puts a k w)
          (sym Nat (puts a j whole) start (puts_prefix a u v))
          (trans
            Nat
            (puts a j whole)
            (puts a j w)
            (puts a k w)
            (cong (List t) Nat whole w (puts a j) eq)
            (cong Nat Nat j k (λn. puts a n w) size))

theorem here_from_prefix
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (p : Option a)
      (rest : List a)
      (k : Nat)
    : ‖ PrefixOf
        (Cell a)
        (lang a c has word (padded c (any_inner (edges c r)) r))
        (cells a (copies a word (edges c r)) p rest)
        k ‖
      → here a
        (found_lang a c has word r)
        p rest
        (puts a k (cells a (copies a word (edges c r)) p rest)) =
  λh.
    let
      w : List (Cell a) = cells a (copies a word (edges c r)) p rest;
      l : Option a → List a → Option a → Omega = found_lang a c has word r
    in
      elim_trunc
        (here a l p rest (puts a k w))
        (λs.
          match s {
            MkPrefixOf u v eq size hu ↦
              carry
                Nat
                (here a l p rest)
                (length a (bytes a u))
                (puts a k w)
                (cut_puts a u v w k eq size)
                (here_from_cut a c has word r p rest u v eq hu)
          })
        h

theorem gap_star_full
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (i : Nat)
      (p : Option a)
      (q : Option a)
    : lang a c has word (gap_star c) (gaps a i p q) =
  trunc_intro
    (MkPieces
      (Cell a)
      (lang a c has word (Sym (Probe c) (AnyGap c)))
      (gaps a i p q)
      (singles a i p q)
      (singles_concat a i p q)
      (singles_all a c has word i p q))

fn span_cells
      (a : Type)
      (c : Type)
      (word : a → Bool)
      (r : Regex (Item c))
      (p : Option a)
      (rest : List a)
    : List (Cell a) =
  cells a (copies a word (edges c r)) p rest

fn pad_lang
      (a : Type) (c : Type) (has : c → a → Bool) (word : a → Bool) (r : Regex (Item c))
    : List (Cell a) → Omega =
  lang a c has word (padded c (any_inner (edges c r)) r)

data PaddedPrefix
      (a : Type) (l : List (Cell a) → Omega) (w : List (Cell a)) (n : Nat)
    : Type
    where {
  MkPaddedPrefix :
    (k : Nat) → Equal Nat n (puts a k w) → PrefixOf (Cell a) l w k → PaddedPrefix a l w n
}

theorem pad_prefix_intro
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (p : Option a)
      (u : List a)
      (v : List a)
      (i : Nat)
      (found : List (Cell a))
      (after : List (Cell a))
    : Equal
        (List (Cell a))
        (app
          (Cell a)
          (gaps a i p (next_neighbour a (app a u v) (None a)))
          (app (Cell a) found after))
        (span_cells a c word r p (app a u v))
      → Equal (List a) (bytes a found) u
      → lang a c has word (compiled c (any_inner (edges c r)) r) found
      → ‖ PaddedPrefix a
        (pad_lang a c has word r)
        (span_cells a c word r p (app a u v))
        (length a u) ‖ =
  λsplit.
    λsame.
      λcert.
        let
          q : Option a = next_neighbour a (app a u v) (None a);
          extra : List (Cell a) = gaps a i p q;
          lead : List (Cell a) = app (Cell a) extra found;
          w : List (Cell a) = span_cells a c word r p (app a u v);
          l : List (Cell a) → Omega = pad_lang a c has word r;
          eq : Equal (List (Cell a)) (app (Cell a) lead after) w =
            trans
              (List (Cell a))
              (app (Cell a) lead after)
              (app (Cell a) extra (app (Cell a) found after))
              w
              ((proof assoc for list_append) (Cell a) extra found after)
              split;
          erase : Equal (List a) (bytes a lead) u =
            trans (List a) (bytes a lead) (bytes a found) u (gaps_bytes a p q i found) same
        in
          trunc_intro
            (MkPaddedPrefix
              a
              l
              w
              (length a u)
              (length (Cell a) lead)
              (trans
                Nat
                (length a u)
                (length a (bytes a lead))
                (puts a (length (Cell a) lead) w)
                (cong
                  (List a)
                  Nat
                  u
                  (bytes a lead)
                  (length a)
                  (sym (List a) (bytes a lead) u erase))
                (cut_puts a lead after w (length (Cell a) lead) eq Refl))
              (MkPrefixOf
                (Cell a)
                l
                w
                (length (Cell a) lead)
                lead
                after
                eq
                Refl
                (cat_lang
                  (Cell a)
                  (lang a c has word (gap_star c))
                  (lang a c has word (compiled c (any_inner (edges c r)) r))
                  extra
                  found
                  (gap_star_full a c has word i p q)
                  cert)))

theorem padded_prefix
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (p : Option a)
      (u : List a)
      (v : List a)
    : found_lang a c has word r p u (next_neighbour a v (None a))
      → ‖ PaddedPrefix a
        (pad_lang a c has word r)
        (span_cells a c word r p (app a u v))
        (length a u) ‖ =
  λcert.
    let
      es : List Edge = edges c r;
      f : Bool = any_inner es;
      m : Option a → Option a → Nat = copies a word es;
      n : Option a → Option a → Nat = need a word es;
      l : List (Cell a) → Omega = lang a c has word (compiled c f r);
      full : (b : Option a) → (d : Option a) → le (double (n b d)) (m b d) =
        λb. λd. (proof refl for leq_nat) (double (n b d));
      fits : (b : Option a) → (d : Option a) → le (n b d) (m b d) =
        λb. λd. leq_nat_add_left_bound (n b d) (n b d)
    in
      elim_trunc
        (‖ PaddedPrefix
          a
          (pad_lang a c has word r)
          (span_cells a c word r p (app a u v))
          (length a u) ‖)
        (λk.
          match k {
            MkCellCut i found after split same member ↦
              pad_prefix_intro a c has word r p u v i found after split same member
          })
        (inside_cut
          a
          f
          m
          l
          n
          fits
          p
          u
          v
          (complete
            a
            c
            has
            word
            f
            m
            (λx.
              λy.
                λh.
                  cong
                    Nat
                    Nat
                    (n (Some a x) (Some a y))
                    Zero
                    double
                    (quiet_need a word es x y h))
            r
            full
            p
            u
            (next_neighbour a v (None a))
            cert))

theorem here_complete_witness
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (p : Option a)
      (rest : List a)
      (n : Nat)
    : here a (found_lang a c has word r) p rest n
      → ‖ PaddedPrefix a (pad_lang a c has word r) (span_cells a c word r p rest) n ‖ =
  λh.
    elim_trunc
      (‖ PaddedPrefix a (pad_lang a c has word r) (span_cells a c word r p rest) n ‖)
      (λk.
        match k {
          MkHereAt u v split size member ↦
            carry
              Nat
              (λi.
                ‖ PaddedPrefix a (pad_lang a c has word r) (span_cells a c word r p rest) i ‖)
              (length a u)
              n
              size
              (carry
                (List a)
                (λw.
                  ‖ PaddedPrefix a
                    (pad_lang a c has word r)
                    (span_cells a c word r p w)
                    (length a u) ‖)
                (app a u v)
                rest
                split
                (padded_prefix a c has word r p u v member))
        })
      h

fn here_selected
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (p : Option a)
      (rest : List a)
      (o : Option Nat)
    : Omega =
  match o {
    None ↦ Top;
    Some n ↦ here a l p rest n
  }

fn here_bound (n : Nat) (o : Option Nat) : Omega =
  match o {
    None ↦ Bottom;
    Some k ↦ le n k
  }

fn best_cells
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (p : Option a)
      (rest : List a)
    : Option Nat =
  regex_longest_prefix
    (Cell a)
    (Probe c)
    (probe a c has word)
    (padded c (any_inner (edges c r)) r)
    (span_cells a c word r p rest)

fn byte_extent (a : Type) (w : List (Cell a)) (o : Option Nat) : Option Nat =
  match o {
    None ↦ None Nat;
    Some k ↦ Some Nat (puts a k w)
  }

theorem selected_cells
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (p : Option a)
      (rest : List a)
      (o : Option Nat)
    : Equal (Option Nat) (best_cells a c has word r p rest) o
      → here_selected a
        (found_lang a c has word r)
        p rest
        (byte_extent a (span_cells a c word r p rest) o) =
  match o {
    None ↦ λeq. Proved;
    Some k ↦
      λeq.
        here_from_prefix
          a
          c
          has
          word
          r
          p
          rest
          k
          (regex_longest_prefix_sound
            (Cell a)
            (Probe c)
            (probe a c has word)
            (padded c (any_inner (edges c r)) r)
            (span_cells a c word r p rest)
            k
            eq)
  }

theorem local_sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (p : Option a)
      (rest : List a)
    : here_selected a (found_lang a c has word r) p rest (longest_here a c has word r p rest) =
  selected_cells a c has word r p rest (best_cells a c has word r p rest) Refl

theorem bounded_cells
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (p : Option a)
      (rest : List a)
      (n : Nat)
      (o : Option Nat)
    : Equal (Option Nat) (best_cells a c has word r p rest) o
      → PaddedPrefix a (pad_lang a c has word r) (span_cells a c word r p rest) n
      → here_bound n (byte_extent a (span_cells a c word r p rest) o) =
  match o {
    None ↦
      λeq.
        λh.
          match h {
            MkPaddedPrefix k size cert ↦
              regex_longest_prefix_none
                (Cell a)
                (Probe c)
                (probe a c has word)
                (padded c (any_inner (edges c r)) r)
                (span_cells a c word r p rest)
                k
                eq
                (trunc_intro cert)
          };
    Some j ↦
      λeq.
        λh.
          match h {
            MkPaddedPrefix k size cert ↦
              carry
                Nat
                (λi. le i (puts a j (span_cells a c word r p rest)))
                (puts a k (span_cells a c word r p rest))
                n
                (sym Nat n (puts a k (span_cells a c word r p rest)) size)
                (put_order
                  a
                  (span_cells a c word r p rest)
                  k
                  j
                  (regex_longest_prefix_longest
                    (Cell a)
                    (Probe c)
                    (probe a c has word)
                    (padded c (any_inner (edges c r)) r)
                    (span_cells a c word r p rest)
                    j
                    k
                    eq
                    (trunc_intro cert)))
          }
  }

theorem local_bound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (p : Option a)
      (rest : List a)
      (n : Nat)
    : here a (found_lang a c has word r) p rest n
      → here_bound n (longest_here a c has word r p rest) =
  λh.
    elim_trunc
      (here_bound n (longest_here a c has word r p rest))
      (bounded_cells a c has word r p rest n (best_cells a c has word r p rest) Refl)
      (here_complete_witness a c has word r p rest n h)

data ScanAt
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (p : Option a)
      (rest : List a)
      (at : Nat)
      (s : Nat)
      (n : Nat)
    : Type
    where {
  MkScanAt :
    (before : List a)
    → (u : List a)
    → (v : List a)
    → Equal (List a) (app a before (app a u v)) rest
    → Equal Nat (add at (length a before)) s
    → Equal Nat (length a u) n
    → l (previous_neighbour a p before) u (next_neighbour a v (None a))
    → ScanAt a l p rest at s n
}

fn scan_span
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (p : Option a)
      (rest : List a)
      (at : Nat)
      (s : Nat)
      (n : Nat)
    : Omega =
  ‖ ScanAt a l p rest at s n ‖

fn scan_sound
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (p : Option a)
      (rest : List a)
      (at : Nat)
      (o : Option RegexMatchSpan)
    : Omega =
  match o {
    None ↦ Top;
    Some value ↦
      match value {
        ByteSpan s n ↦ scan_span a l p rest at s n
      }
  }

fn pick_span
      (hit : Option Nat) (at : Nat) (later : Option RegexMatchSpan)
    : Option RegexMatchSpan =
  match hit {
    None ↦ later;
    Some n ↦ Some RegexMatchSpan (ByteSpan at n)
  }

theorem select_span_sound
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (p : Option a)
      (rest : List a)
      (at : Nat)
      (hit : Option Nat)
      (later : Option RegexMatchSpan)
    : here_selected a l p rest hit
      → scan_sound a l p rest at later
      → scan_sound a l p rest at (pick_span hit at later) =
  match hit {
    None ↦ λfirst. λnext. next;
    Some n ↦
      λfirst.
        λnext.
          elim_trunc
            (scan_span a l p rest at at n)
            (λh.
              match h {
                MkHereAt u v eq size member ↦
                  trunc_intro (MkScanAt a l p rest at at n (Nil a) u v eq Refl size member)
              })
            first
  }

theorem scan_prepend
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (p : Option a)
      (x : a)
      (rest : List a)
      (at : Nat)
      (o : Option RegexMatchSpan)
    : scan_sound a l (Some a x) rest (Suc at) o → scan_sound a l p (Cons a x rest) at o =
  match o {
    None ↦ λh. h;
    Some span_value ↦
      match span_value {
        ByteSpan s n ↦
          λh.
            elim_trunc
              (scan_span a l p (Cons a x rest) at s n)
              (λw.
                match w {
                  MkScanAt b u v eq offset size member ↦
                    trunc_intro
                      (MkScanAt
                        a
                        l
                        p
                        (Cons a x rest)
                        at
                        s
                        n
                        (Cons a x b)
                        u
                        v
                        (cong (List a) (List a) (app a b (app a u v)) rest (Cons a x) eq)
                        (trans
                          Nat
                          (Suc (add at (length a b)))
                          (add (Suc at) (length a b))
                          s
                          (sym
                            Nat
                            (add (Suc at) (length a b))
                            (Suc (add at (length a b)))
                            ((proof suc_l for add) at (length a b)))
                          offset)
                        size
                        member)
                })
              h
      }
  }

theorem first_sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (rest : List a)
    : (p : Option a)
      → (at : Nat)
      → scan_sound a
        (found_lang a c has word r)
        p rest at
        (first_span a c has word r p rest at) =
  match rest {
    Nil ↦
      λp.
        λat.
          select_span_sound
            a
            (found_lang a c has word r)
            p
            (Nil a)
            at
            (longest_here a c has word r p (Nil a))
            (None RegexMatchSpan)
            (local_sound a c has word r p (Nil a))
            Proved;
    Cons x xs ↦
      λp.
        λat.
          select_span_sound
            a
            (found_lang a c has word r)
            p
            (Cons a x xs)
            at
            (longest_here a c has word r p (Cons a x xs))
            (first_span a c has word r (Some a x) xs (Suc at))
            (local_sound a c has word r p (Cons a x xs))
            (scan_prepend
              a
              (found_lang a c has word r)
              p
              x
              xs
              at
              (first_span a c has word r (Some a x) xs (Suc at))
              (first_sound a c has word r xs (Some a x) (Suc at)))
  }

fn byte_scan_sound
      (r : Regex (Item ByteClass)) (line : List UInt8) (out : Option RegexMatchSpan)
    : Omega =
  scan_sound
    UInt8
    (found_lang UInt8 ByteClass accepts_byte word_byte r)
    (None UInt8)
    line
    Zero
    out

fn span_gate (found : Bool) (o : Option RegexMatchSpan) : Option RegexMatchSpan =
  match found {
    False ↦ None RegexMatchSpan;
    True ↦ o
  }

theorem sound_gate
      (r : Regex (Item ByteClass)) (line : List UInt8) (b : Bool) (o : Option RegexMatchSpan)
    : byte_scan_sound r line o → byte_scan_sound r line (span_gate b o) =
  match b {
    False ↦ λh. Proved;
    True ↦ λh. h
  }

theorem span_from_scan
      (r : Regex (Item ByteClass)) (line : List UInt8) (s : Nat) (n : Nat)
    : byte_scan_sound r line (Some RegexMatchSpan (ByteSpan s n)) → span_lang r line s n =
  λh.
    elim_trunc
      (span_lang r line s n)
      (λw.
        match w {
          MkScanAt b u v eq offset size cert ↦
            trunc_intro
              (MkSpanAt
                UInt8
                (found_lang UInt8 ByteClass accepts_byte word_byte r)
                line
                s
                n
                b
                u
                v
                eq
                (trans
                  Nat
                  (length UInt8 b)
                  (add Zero (length UInt8 b))
                  s
                  (sym
                    Nat
                    (add Zero (length UInt8 b))
                    (length UInt8 b)
                    ((proof zero_l for add) (length UInt8 b)))
                  offset)
                size
                cert)
        })
      h

pub theorem basic_regex_match_span_sound
      (r : Regex (Item ByteClass)) (line : List UInt8) (s : Nat) (n : Nat)
    : Equal
        (Option RegexMatchSpan)
        (basic_regex_match_span r line)
        (Some RegexMatchSpan (ByteSpan s n))
      → span_lang r line s n =
  λeq.
    span_from_scan
      r
      line
      s
      n
      (carry
        (Option RegexMatchSpan)
        (byte_scan_sound r line)
        (basic_regex_match_span r line)
        (Some RegexMatchSpan (ByteSpan s n))
        eq
        (sound_gate
          r
          line
          (basic_regex_search r line)
          (first_span UInt8 ByteClass accepts_byte word_byte r (None UInt8) line Zero)
          (first_sound UInt8 ByteClass accepts_byte word_byte r line (None UInt8) Zero)))

fn starts_before (i : Nat) (n : Nat) (out : Option RegexMatchSpan) : Omega =
  match out {
    None ↦ Bottom;
    Some span_value ↦
      match span_value {
        ByteSpan s k ↦ ‖ And (le s i) (Equal Nat s i → le n k) ‖
      }
  }

theorem before_next (at : Nat) : le (Suc at) at → Bottom =
  match at {
    Zero ↦ λh. h;
    Suc j ↦ before_next j
  }

theorem earlier_selection
      (at : Nat) (extra : Nat) (n : Nat) (k : Nat)
    : starts_before (Suc (add at extra)) n (Some RegexMatchSpan (ByteSpan at k)) =
  both
    (le at (Suc (add at extra)))
    (Equal Nat at (Suc (add at extra)) → le n k)
    (leq_nat_weaken_right at (add at extra) (leq_nat_add_left_bound at extra))
    (λeq.
      absurd
        (before_next
          at
          (carry
            Nat
            (le (Suc at))
            (Suc (add at extra))
            at
            (sym Nat at (Suc (add at extra)) eq)
            (leq_nat_add_left_bound at extra))))

theorem bound_pick_here
      (n : Nat) (at : Nat) (hit : Option Nat) (later : Option RegexMatchSpan)
    : here_bound n hit → starts_before at n (pick_span hit at later) =
  match hit {
    None ↦ λh. absurd h;
    Some k ↦
      λh. both (le at at) (Equal Nat at at → le n k) ((proof refl for leq_nat) at) (λeq. h)
  }

theorem bound_pick_later
      (at : Nat) (extra : Nat) (n : Nat) (hit : Option Nat) (later : Option RegexMatchSpan)
    : starts_before (add (Suc at) extra) n later
      → starts_before (Suc (add at extra)) n (pick_span hit at later) =
  match hit {
    None ↦
      λh.
        carry
          Nat
          (λi. starts_before i n later)
          (add (Suc at) extra)
          (Suc (add at extra))
          ((proof suc_l for add) at extra)
          h;
    Some k ↦ λh. earlier_selection at extra n k
  }

theorem current_bound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (rest : List a)
    : (p : Option a)
      → (at : Nat)
      → (n : Nat)
      → here a (found_lang a c has word r) p rest n
      → starts_before at n (first_span a c has word r p rest at) =
  match rest {
    Nil ↦
      λp.
        λat.
          λn.
            λh.
              bound_pick_here
                n
                at
                (longest_here a c has word r p (Nil a))
                (None RegexMatchSpan)
                (local_bound a c has word r p (Nil a) n h);
    Cons x xs ↦
      λp.
        λat.
          λn.
            λh.
              bound_pick_here
                n
                at
                (longest_here a c has word r p (Cons a x xs))
                (first_span a c has word r (Some a x) xs (Suc at))
                (local_bound a c has word r p (Cons a x xs) n h)
  }

theorem first_bound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (before : List a)
    : (p : Option a)
      → (rest : List a)
      → (at : Nat)
      → (n : Nat)
      → here a (found_lang a c has word r) (previous_neighbour a p before) rest n
      → starts_before
        (add at (length a before))
        n
        (first_span a c has word r p (app a before rest) at) =
  match before {
    Nil ↦ λp. λrest. λat. λn. current_bound a c has word r rest p at n;
    Cons x xs ↦
      λp.
        λrest.
          λat.
            λn.
              λh.
                bound_pick_later
                  at
                  (length a xs)
                  n
                  (longest_here a c has word r p (Cons a x (app a xs rest)))
                  (first_span a c has word r (Some a x) (app a xs rest) (Suc at))
                  (first_bound a c has word r xs (Some a x) rest (Suc at) n h)
  }

theorem scan_orders
      (r : Regex (Item ByteClass)) (line : List UInt8) (i : Nat) (k : Nat)
    : span_lang r line i k
      → starts_before i k
        (first_span UInt8 ByteClass accepts_byte word_byte r (None UInt8) line Zero) =
  λh.
    elim_trunc
      (starts_before
        i
        k
        (first_span UInt8 ByteClass accepts_byte word_byte r (None UInt8) line Zero))
      (λw.
        match w {
          MkSpanAt b u v eq offset size cert ↦
            scan_order_cut r line i k b u v eq offset size cert
        })
      h

theorem scan_order_cut
      (r : Regex (Item ByteClass))
      (line : List UInt8)
      (i : Nat)
      (k : Nat)
      (b : List UInt8)
      (u : List UInt8)
      (v : List UInt8)
    : Equal (List UInt8) (app UInt8 b (app UInt8 u v)) line
      → Equal Nat (length UInt8 b) i
      → Equal Nat (length UInt8 u) k
      → byte_lang r
        (previous_neighbour UInt8 (None UInt8) b)
        u
        (next_neighbour UInt8 v (None UInt8))
      → starts_before i k
        (first_span UInt8 ByteClass accepts_byte word_byte r (None UInt8) line Zero) =
  λeq.
    λoffset.
      λsize.
        λcert.
          let
            p : Option UInt8 = previous_neighbour UInt8 (None UInt8) b;
            at : Nat = add Zero (length UInt8 b);
            rest : List UInt8 = app UInt8 u v;
            origin : List UInt8 = app UInt8 b rest
          in
            carry
              (List UInt8)
              (λw.
                starts_before
                  i
                  k
                  (first_span UInt8 ByteClass accepts_byte word_byte r (None UInt8) w Zero))
              origin
              line
              eq
              (carry
                Nat
                (λj.
                  starts_before
                    j
                    k
                    (first_span
                      UInt8
                      ByteClass
                      accepts_byte
                      word_byte
                      r
                      (None UInt8)
                      origin
                      Zero))
                at
                i
                (trans
                  Nat
                  at
                  (length UInt8 b)
                  i
                  ((proof zero_l for add) (length UInt8 b))
                  offset)
                (first_bound
                  UInt8
                  ByteClass
                  accepts_byte
                  word_byte
                  r
                  b
                  (None UInt8)
                  rest
                  Zero
                  k
                  (here_intro UInt8 (byte_lang r) p (app UInt8 u v) k u v Refl size cert)))

theorem span_occurs
      (r : Regex (Item ByteClass)) (line : List UInt8) (i : Nat) (k : Nat)
    : span_lang r line i k → ‖ Occurrence UInt8 (byte_lang r) line ‖ =
  λh.
    elim_trunc
      (‖ Occurrence UInt8 (byte_lang r) line ‖)
      (λw.
        match w {
          MkSpanAt b u v eq offset size cert ↦
            trunc_intro (MkOccurrence UInt8 (byte_lang r) line b u v eq cert)
        })
      h

theorem span_orders
      (r : Regex (Item ByteClass)) (line : List UInt8) (i : Nat) (k : Nat)
    : span_lang r line i k → starts_before i k (basic_regex_match_span r line) =
  λh.
    carry
      Bool
      (λb.
        starts_before
          i
          k
          (span_gate
            b
            (first_span UInt8 ByteClass accepts_byte word_byte r (None UInt8) line Zero)))
      True
      (basic_regex_search r line)
      (sym
        Bool
        (basic_regex_search r line)
        True
        (basic_regex_search_complete r line (span_occurs r line i k h)))
      (scan_orders r line i k h)

pub theorem basic_regex_match_span_leftmost
      (r : Regex (Item ByteClass)) (line : List UInt8) (s : Nat) (n : Nat) (i : Nat) (k : Nat)
    : Equal
        (Option RegexMatchSpan)
        (basic_regex_match_span r line)
        (Some RegexMatchSpan (ByteSpan s n))
      → span_lang r line i k
      → le s i =
  λeq.
    λh.
      use_and
        (le s i)
        (Equal Nat s i → le k n)
        (le s i)
        (carry
          (Option RegexMatchSpan)
          (starts_before i k)
          (basic_regex_match_span r line)
          (Some RegexMatchSpan (ByteSpan s n))
          eq
          (span_orders r line i k h))
        (λbefore. λunused. before)

pub theorem basic_regex_match_span_longest
      (r : Regex (Item ByteClass)) (line : List UInt8) (s : Nat) (n : Nat) (k : Nat)
    : Equal
        (Option RegexMatchSpan)
        (basic_regex_match_span r line)
        (Some RegexMatchSpan (ByteSpan s n))
      → span_lang r line s k
      → le k n =
  λeq.
    λh.
      use_and
        (le s s)
        (Equal Nat s s → le k n)
        (le k n)
        (carry
          (Option RegexMatchSpan)
          (starts_before s k)
          (basic_regex_match_span r line)
          (Some RegexMatchSpan (ByteSpan s n))
          eq
          (span_orders r line s k h))
        (λunused. λlonger. longer Refl)

theorem no_selected
      (i : Nat) (k : Nat) (out : Option RegexMatchSpan)
    : starts_before i k out → Equal (Option RegexMatchSpan) out (None RegexMatchSpan) → Bottom =
  λh. λeq. carry (Option RegexMatchSpan) (starts_before i k) out (None RegexMatchSpan) eq h

theorem scan_hit_from_occurrence
      (r : Regex (Item ByteClass)) (line : List UInt8)
    : ‖ Occurrence UInt8 (byte_lang r) line ‖
      → Equal
        (Option RegexMatchSpan)
        (first_span UInt8 ByteClass accepts_byte word_byte r (None UInt8) line Zero)
        (None RegexMatchSpan)
      → Bottom =
  λh.
    λeq.
      elim_trunc
        Bottom
        (λw.
          match w {
            MkOccurrence b u v split cert ↦
              no_selected
                (length UInt8 b)
                (length UInt8 u)
                (first_span UInt8 ByteClass accepts_byte word_byte r (None UInt8) line Zero)
                (scan_order_cut
                  r
                  line
                  (length UInt8 b)
                  (length UInt8 u)
                  b
                  u
                  v
                  split
                  Refl
                  Refl
                  cert)
                eq
          })
        h

theorem none_at_gate
      (r : Regex (Item ByteClass)) (line : List UInt8) (b : Bool)
    : Equal Bool (basic_regex_search r line) b
      → Equal
        (Option RegexMatchSpan)
        (span_gate
          b
          (first_span UInt8 ByteClass accepts_byte word_byte r (None UInt8) line Zero))
        (None RegexMatchSpan)
      → Equal Bool b False =
  match b {
    False ↦ λchecked. λeq. Proved;
    True ↦
      λchecked.
        λeq. scan_hit_from_occurrence r line (basic_regex_search_sound r line checked) eq
  }

pub theorem basic_regex_match_span_none
      (r : Regex (Item ByteClass)) (line : List UInt8)
    : Equal (Option RegexMatchSpan) (basic_regex_match_span r line) (None RegexMatchSpan)
      → Equal Bool (basic_regex_search r line) False =
  none_at_gate r line (basic_regex_search r line) Refl

theorem start_joined
      (r : Regex (Item ByteClass)) (p : Option UInt8) (u : List UInt8) (q : Option UInt8)
    : byte_lang (at_line_start r) p u q
      → ‖ And (Equal Bool (absent UInt8 p) True) (byte_lang r p u q) ‖ =
  λh.
    let goal : Omega =
      ‖ And (Equal Bool (absent UInt8 p) True) (byte_lang r p u q) ‖
    in
      elim_trunc
        goal
        (λw.
          match w {
            MkJoined v w eq edge body ↦
              use_and
                (Equal Bool (absent UInt8 p) True)
                (Equal (List UInt8) v (Nil UInt8))
                goal
                edge
                (λchecked.
                  λempty.
                    both
                      (Equal Bool (absent UInt8 p) True)
                      (byte_lang r p u q)
                      checked
                      (strip_line_start r p q v w u eq empty body))
          })
        h

theorem strip_line_start
      (r : Regex (Item ByteClass))
      (p : Option UInt8)
      (q : Option UInt8)
      (v : List UInt8)
      (w : List UInt8)
      (u : List UInt8)
    : Equal (List UInt8) (app UInt8 v w) u
      → Equal (List UInt8) v (Nil UInt8)
      → byte_lang r (previous_neighbour UInt8 p v) w q
      → byte_lang r p u q =
  λeq.
    λempty.
      λcert.
        carry
          (List UInt8)
          (λz. byte_lang r p z q)
          w
          u
          (trans
            (List UInt8)
            w
            (app UInt8 v w)
            u
            (cong
              (List UInt8)
              (List UInt8)
              (Nil UInt8)
              v
              (λz. app UInt8 z w)
              (sym (List UInt8) v (Nil UInt8) empty))
            eq)
          (carry
            (Option UInt8)
            (λz. byte_lang r z w q)
            (previous_neighbour UInt8 p v)
            p
            (cong (List UInt8) (Option UInt8) v (Nil UInt8) (previous_neighbour UInt8 p) empty)
            cert)

theorem preceded
      (a : Type) (b : List a)
    : (x : a) → Equal Bool (absent a (previous_neighbour a (Some a x) b)) True → Bottom =
  match b {
    Nil ↦ λx. λh. h;
    Cons y ys ↦ λx. preceded a ys y
  }

theorem start_length
      (a : Type) (b : List a)
    : Equal Bool (absent a (previous_neighbour a (None a) b)) True
      → Equal Nat (length a b) Zero =
  match b {
    Nil ↦ λh. Proved;
    Cons x xs ↦ λh. absurd (preceded a xs x h)
  }

theorem start_from_length
      (a : Type) (b : List a)
    : Equal Nat (length a b) Zero
      → Equal Bool (absent a (previous_neighbour a (None a) b)) True =
  match b {
    Nil ↦ λh. Proved;
    Cons x xs ↦ λh. absurd h
  }

theorem span_intro
      (r : Regex (Item ByteClass))
      (line : List UInt8)
      (s : Nat)
      (n : Nat)
      (b : List UInt8)
      (u : List UInt8)
      (v : List UInt8)
    : Equal (List UInt8) (app UInt8 b (app UInt8 u v)) line
      → Equal Nat (length UInt8 b) s
      → Equal Nat (length UInt8 u) n
      → byte_lang r
        (previous_neighbour UInt8 (None UInt8) b)
        u
        (next_neighbour UInt8 v (None UInt8))
      → span_lang r line s n =
  λeq.
    λoffset.
      λsize.
        λcert. trunc_intro (MkSpanAt UInt8 (byte_lang r) line s n b u v eq offset size cert)

theorem anchored_cut
      (r : Regex (Item ByteClass))
      (line : List UInt8)
      (s : Nat)
      (n : Nat)
      (b : List UInt8)
      (u : List UInt8)
      (v : List UInt8)
    : Equal (List UInt8) (app UInt8 b (app UInt8 u v)) line
      → Equal Nat (length UInt8 b) s
      → Equal Nat (length UInt8 u) n
      → byte_lang
        (at_line_start r)
        (previous_neighbour UInt8 (None UInt8) b)
        u
        (next_neighbour UInt8 v (None UInt8))
      → ‖ And (Equal Nat s Zero) (span_lang r line Zero n) ‖ =
  λeq.
    λoffset.
      λsize.
        λcert.
          let
            p : Option UInt8 = previous_neighbour UInt8 (None UInt8) b;
            q : Option UInt8 = next_neighbour UInt8 v (None UInt8)
          in
            use_and
              (Equal Bool (absent UInt8 p) True)
              (byte_lang r p u q)
              (‖ And (Equal Nat s Zero) (span_lang r line Zero n) ‖)
              (start_joined r p u q cert)
              (λchecked.
                λmember.
                  let at_zero : Equal Nat (length UInt8 b) Zero =
                    start_length UInt8 b checked
                  in
                    both
                      (Equal Nat s Zero)
                      (span_lang r line Zero n)
                      (trans
                        Nat
                        s
                        (length UInt8 b)
                        Zero
                        (sym Nat (length UInt8 b) s offset)
                        at_zero)
                      (span_intro r line Zero n b u v eq at_zero size member))

pub theorem at_line_start_sound
      (r : Regex (Item ByteClass)) (line : List UInt8) (s : Nat) (n : Nat)
    : span_lang (at_line_start r) line s n
      → ‖ And (Equal Nat s Zero) (span_lang r line Zero n) ‖ =
  λh.
    elim_trunc
      (‖ And (Equal Nat s Zero) (span_lang r line Zero n) ‖)
      (λw.
        match w {
          MkSpanAt b u v split offset size cert ↦
            anchored_cut r line s n b u v split offset size cert
        })
      h

theorem start_join
      (r : Regex (Item ByteClass)) (p : Option UInt8) (u : List UInt8) (q : Option UInt8)
    : Equal Bool (absent UInt8 p) True → byte_lang r p u q → byte_lang (at_line_start r) p u q =
  λat_zero.
    λcert.
      trunc_intro
        (MkJoined
          UInt8
          (byte_lang (Sym (Item ByteClass) (At ByteClass LineStart)))
          (byte_lang r)
          p
          u
          q
          (Nil UInt8)
          u
          Refl
          (both
            (Equal Bool (absent UInt8 p) True)
            (Equal (List UInt8) (Nil UInt8) (Nil UInt8))
            at_zero
            Proved)
          cert)

pub theorem at_line_start_complete
      (r : Regex (Item ByteClass)) (line : List UInt8) (n : Nat)
    : span_lang r line Zero n → span_lang (at_line_start r) line Zero n =
  λh.
    elim_trunc
      (span_lang (at_line_start r) line Zero n)
      (λw.
        match w {
          MkSpanAt b u v split offset size cert ↦
            span_intro
              (at_line_start r)
              line
              Zero
              n
              b
              u
              v
              split
              offset
              size
              (start_join
                r
                (previous_neighbour UInt8 (None UInt8) b)
                u
                (next_neighbour UInt8 v (None UInt8))
                (start_from_length UInt8 b offset)
                cert)
        })
      h
```

### Plain-pattern laws

Induction on the literal word proves that a matching span equals the
pattern, independently of the scan. The parser and plain-pattern predicate
share the byte classification.

```ken
theorem literal_atom_sound
      (b : UInt8) (w : List UInt8) (p : Option UInt8) (q : Option UInt8)
    : byte_lang (literal_atom b) p w q → literal_equal b w =
  match w {
    Nil ↦ λh. absurd h;
    Cons x rest ↦
      λh.
        use_and
          (Equal Bool (uint8_deceq_eq b x) True)
          (Equal (List UInt8) rest (Nil UInt8))
          (literal_equal b (Cons UInt8 x rest))
          h
          (λhe.
            λhr.
              trans
                (List UInt8)
                (Cons UInt8 x rest)
                (Cons UInt8 b rest)
                (Cons UInt8 b (Nil UInt8))
                (cong
                  UInt8
                  (List UInt8)
                  x
                  b
                  (λz. Cons UInt8 z rest)
                  (sym UInt8 b x (uint8_deceq_sound b x he)))
                (cong (List UInt8) (List UInt8) rest (Nil UInt8) (Cons UInt8 b) hr))
  }

theorem byte_eq_self (b : UInt8) : Equal Bool (uint8_deceq_eq b b) True =
  uint8_deceq_complete b b Refl

theorem empty_tail_eq : Equal (List UInt8) (Nil UInt8) (Nil UInt8) = Proved

theorem literal_atom_self
      (b : UInt8) (p : Option UInt8) (q : Option UInt8)
    : byte_lang (literal_atom b) p (Cons UInt8 b (Nil UInt8)) q =
  both
    (Equal Bool (uint8_deceq_eq b b) True)
    (Equal (List UInt8) (Nil UInt8) (Nil UInt8))
    (byte_eq_self b)
    empty_tail_eq

theorem literal_sound
      (k : List UInt8)
    : (w : List UInt8)
      → (p : Option UInt8)
      → (q : Option UInt8)
      → byte_lang (plain_expression k) p w q
      → Equal (List UInt8) w k =
  match k {
    Nil ↦ λw. λp. λq. λh. h;
    Cons b rest ↦
      λw.
        λp.
          λq.
            λh.
              elim_trunc
                (Equal (List UInt8) w (Cons UInt8 b rest))
                (λj.
                  match j {
                    MkJoined u v split pu pv ↦
                      let
                        ht : Equal (List UInt8) v rest =
                          literal_sound rest v (previous_neighbour UInt8 p u) q pv;
                        hd : literal_equal b u =
                          literal_atom_sound b u p (next_neighbour UInt8 v q) pu
                      in
                        trans
                          (List UInt8)
                          w
                          (list_append UInt8 u v)
                          (Cons UInt8 b rest)
                          (sym (List UInt8) (list_append UInt8 u v) w split)
                          (trans
                            (List UInt8)
                            (list_append UInt8 u v)
                            (Cons UInt8 b v)
                            (Cons UInt8 b rest)
                            (cong
                              (List UInt8)
                              (List UInt8)
                              u
                              (Cons UInt8 b (Nil UInt8))
                              (λz. list_append UInt8 z v)
                              hd)
                            (cong (List UInt8) (List UInt8) v rest (Cons UInt8 b) ht))
                  })
                h
  }

theorem list_self (w : List UInt8) : Equal (List UInt8) w w = Refl

theorem literal_complete
      (k : List UInt8)
    : (p : Option UInt8) → (q : Option UInt8) → byte_lang (plain_expression k) p k q =
  match k {
    Nil ↦ λp. λq. Proved;
    Cons b rest ↦
      λp.
        λq.
          trunc_intro
            (MkJoined
              UInt8
              (byte_lang (literal_atom b))
              (byte_lang (plain_expression rest))
              p
              (Cons UInt8 b rest)
              q
              (Cons UInt8 b (Nil UInt8))
              rest
              (list_self (Cons UInt8 b rest))
              (literal_atom_self b p (next_neighbour UInt8 rest q))
              (literal_complete rest (Some UInt8 b) q))
  }

pub theorem basic_regex_plain_sound
      (p : List UInt8) (line : List UInt8)
    : Equal Bool (plain_pattern p) True
      → ‖ And
        (Equal
          (Result BasicRegexError (Regex (Item ByteClass)))
          (basic_regex p)
          (Ok BasicRegexError (Regex (Item ByteClass)) (plain_expression p)))
        (Equal Bool (basic_regex_search (plain_expression p) line) True → substring p line) ‖ =
  λhp.
    trunc_intro
      (Both
        (Equal
          (Result BasicRegexError (Regex (Item ByteClass)))
          (basic_regex p)
          (Ok BasicRegexError (Regex (Item ByteClass)) (plain_expression p)))
        (Equal Bool (basic_regex_search (plain_expression p) line) True → substring p line)
        (plain_parse p hp)
        (plain_search_sound p line))

pub theorem basic_regex_plain_complete
      (p : List UInt8) (line : List UInt8)
    : Equal Bool (plain_pattern p) True
      → ‖ And
        (Equal
          (Result BasicRegexError (Regex (Item ByteClass)))
          (basic_regex p)
          (Ok BasicRegexError (Regex (Item ByteClass)) (plain_expression p)))
        (substring p line → Equal Bool (basic_regex_search (plain_expression p) line) True) ‖ =
  λhp.
    trunc_intro
      (Both
        (Equal
          (Result BasicRegexError (Regex (Item ByteClass)))
          (basic_regex p)
          (Ok BasicRegexError (Regex (Item ByteClass)) (plain_expression p)))
        (substring p line → Equal Bool (basic_regex_search (plain_expression p) line) True)
        (plain_parse p hp)
        (plain_search_complete p line))

theorem plain_parse
      (p : List UInt8)
    : Equal Bool (plain_pattern p) True
      → Equal
        (Result BasicRegexError (Regex (Item ByteClass)))
        (basic_regex p)
        (Ok BasicRegexError (Regex (Item ByteClass)) (plain_expression p)) =
  cong
    Bool
    (Result BasicRegexError (Regex (Item ByteClass)))
    (plain_pattern p)
    True
    (parse_by p)

theorem plain_search_sound
      (p : List UInt8) (line : List UInt8)
    : Equal Bool (basic_regex_search (plain_expression p) line) True → substring p line =
  λh.
    elim_trunc
      (substring p line)
      (λj.
        match j {
          MkOccurrence before hit after e proof_hit ↦
            trunc_intro
              (MkInfix
                UInt8
                (λw. Equal (List UInt8) w p)
                line
                before
                hit
                after
                e
                (literal_sound
                  p
                  hit
                  (previous_neighbour UInt8 (None UInt8) before)
                  (next_neighbour UInt8 after (None UInt8))
                  proof_hit))
        })
      (basic_regex_search_sound (plain_expression p) line h)

theorem plain_search_complete
      (p : List UInt8) (line : List UInt8)
    : substring p line → Equal Bool (basic_regex_search (plain_expression p) line) True =
  λh. basic_regex_search_complete (plain_expression p) line (substring_occurrence p line h)

theorem substring_occurrence
      (p : List UInt8) (line : List UInt8)
    : substring p line → ‖ Occurrence UInt8 (byte_lang (plain_expression p)) line ‖ =
  λh.
    lift_infix
      UInt8
      (λw. Equal (List UInt8) w p)
      (byte_lang (plain_expression p))
      line
      (λhit. λleft. λright. matched_literal p hit left right)
      h

fn infix_lift_rule
      (a : Type) (pred : List a → Omega) (lang0 : Option a → List a → Option a → Omega)
    : Omega =
  (hit : List a) → (left : Option a) → (right : Option a) → pred hit → lang0 left hit right

theorem lift_infix
      (a : Type)
      (pred : List a → Omega)
      (lang0 : Option a → List a → Option a → Omega)
      (line : List a)
    : infix_lift_rule a pred lang0 → ‖ Infix a pred line ‖ → ‖ Occurrence a lang0 line ‖ =
  λfrom.
    λh.
      elim_trunc
        (‖ Occurrence a lang0 line ‖)
        (λj.
          match j {
            MkInfix before hit after e hv ↦
              trunc_intro
                (MkOccurrence
                  a
                  lang0
                  line
                  before
                  hit
                  after
                  e
                  (from
                    hit
                    (previous_neighbour a (None a) before)
                    (next_neighbour a after (None a))
                    hv))
          })
        h

theorem matched_literal
      (p : List UInt8) (hit : List UInt8) (left : Option UInt8) (right : Option UInt8)
    : Equal (List UInt8) hit p → byte_lang (plain_expression p) left hit right =
  λsame.
    carry
      (List UInt8)
      (λw. byte_lang (plain_expression p) left w right)
      p
      hit
      (sym (List UInt8) hit p same)
      (literal_complete p left right)
```

### Interval laws

A proof of a nonempty count splits at the first piece. The tail is
indexed by the concatenation of the remaining pieces; its neighbours
are exactly those given by `Joined`. Soundness and completeness use
this correspondence in opposite directions.

```ken
fn located
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (ck : List (List a) → Omega)
      (p : Option a)
      (u : List a)
      (q : Option a)
    : Omega =
  ‖ PieceWitness a l ck p u q ‖

data PieceWitness
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (ck : List (List a) → Omega)
      (p : Option a)
      (u : List a)
      (q : Option a)
    : Type
    where {
  MkPieceWitness :
    (ws : List (List a))
    → Equal (List a) (list_concat a ws) u
    → repeat_chain a l p ws q
    → ck ws
    → PieceWitness a l ck p u q
}

fn next_count (a : Type) (ck : List (List a) → Omega) (ws : List (List a)) : Omega =
  match ws {
    Nil ↦ Bottom;
    Cons _ rest ↦ ck rest
  }

theorem located_empty
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (ck : List (List a) → Omega)
      (p : Option a)
      (u : List a)
      (q : Option a)
    : ck (Nil (List a)) → Equal (List a) u (Nil a) → located a l ck p u q =
  λh.
    λe.
      trunc_intro
        (MkPieceWitness a l ck p u q (Nil (List a)) (sym (List a) u (Nil a) e) Proved h)

theorem located_prepend
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (ck : List (List a) → Omega)
      (p : Option a)
      (u : List a)
      (q : Option a)
      (left : List a)
      (right : List a)
    : Equal (List a) (list_append a left right) u
      → l p left (next_neighbour a right q)
      → located a l ck (previous_neighbour a p left) right q
      → located a l (next_count a ck) p u q =
  λe.
    λh.
      λt.
        elim_trunc
          (located a l (next_count a ck) p u q)
          (λw.
            match w {
              MkPieceWitness ws flat ok count ↦
                let
                  head_ok : l p left (next_neighbour a (list_concat a ws) q) =
                    carry
                      (List a)
                      (λz. l p left (next_neighbour a z q))
                      right
                      (list_concat a ws)
                      (sym (List a) (list_concat a ws) right flat)
                      h;
                  all_ok : repeat_chain a l p (Cons (List a) left ws) q =
                    both
                      (l p left (next_neighbour a (list_concat a ws) q))
                      (repeat_chain a l (previous_neighbour a p left) ws q)
                      head_ok
                      ok;
                  split : Equal (List a) (list_append a left (list_concat a ws)) u =
                    trans
                      (List a)
                      (list_append a left (list_concat a ws))
                      (list_append a left right)
                      u
                      (cong
                        (List a)
                        (List a)
                        (list_concat a ws)
                        right
                        (list_append a left)
                        flat)
                      e
                in
                  trunc_intro
                    (MkPieceWitness
                      a
                      l
                      (next_count a ck)
                      p
                      u
                      q
                      (Cons (List a) left ws)
                      split
                      all_ok
                      count)
            })
          t

theorem same_list (a : Type) (w : List a) : Equal (List a) w w = Refl

theorem located_cut
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (ck : List (List a) → Omega)
      (k : Option a → List a → Option a → Omega)
      (p : Option a)
      (u : List a)
      (q : Option a)
    : ((p1 : Option a) → (v : List a) → located a l ck p1 v q → k p1 v q)
      → located a l (next_count a ck) p u q
      → ‖ Joined a l k p u q ‖ =
  λfinish.
    λh.
      elim_trunc
        (‖ Joined a l k p u q ‖)
        (λj.
          match j {
            MkPieceWitness ws e ok count ↦ pieces_cut a l ck k p u q ws finish e ok count
          })
        h

theorem pieces_cut
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (ck : List (List a) → Omega)
      (k : Option a → List a → Option a → Omega)
      (p : Option a)
      (u : List a)
      (q : Option a)
      (ws : List (List a))
    : ((p1 : Option a) → (v : List a) → located a l ck p1 v q → k p1 v q)
      → Equal (List a) (list_concat a ws) u
      → repeat_chain a l p ws q
      → next_count a ck ws
      → ‖ Joined a l k p u q ‖ =
  match ws {
    Nil ↦ λf. λe. λok. λcount. absurd count;
    Cons head tail ↦
      λf.
        λe.
          λok.
            λcount.
              use_and
                (l p head (next_neighbour a (list_concat a tail) q))
                (repeat_chain a l (previous_neighbour a p head) tail q)
                (‖ Joined a l k p u q ‖)
                ok
                (λhd.
                  λtl.
                    let rest : List a =
                      list_concat a tail
                    in
                      trunc_intro
                        (MkJoined
                          a
                          l
                          k
                          p
                          u
                          q
                          head
                          rest
                          e
                          hd
                          (f
                            (previous_neighbour a p head)
                            rest
                            (trunc_intro
                              (MkPieceWitness
                                a
                                l
                                ck
                                (previous_neighbour a p head)
                                rest
                                q
                                tail
                                (same_list a (list_concat a tail))
                                tl
                                count)))))
  }

theorem joined_step
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (ck : List (List a) → Omega)
      (k : Option a → List a → Option a → Omega)
      (p : Option a)
      (u : List a)
      (q : Option a)
    : ((p1 : Option a) → (v : List a) → k p1 v q → located a l ck p1 v q)
      → ‖ Joined a l k p u q ‖
      → located a l (next_count a ck) p u q =
  λf.
    λj.
      elim_trunc
        (located a l (next_count a ck) p u q)
        (λs.
          match s {
            MkJoined v w e hl hr ↦
              located_prepend a l ck p u q v w e hl (f (previous_neighbour a p v) w hr)
          })
        j

fn form
      (a : Type) (c : Type) (has : c → a → Bool) (word : a → Bool) (r : Regex (Item c))
    : Option a → List a → Option a → Omega =
  found_lang a c has word r

theorem recount
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (from : List (List a) → Omega)
      (to : List (List a) → Omega)
      (p : Option a)
      (u : List a)
      (q : Option a)
    : ((ws : List (List a)) → from ws → to ws) → located a l from p u q → located a l to p u q =
  λchange.
    λh.
      elim_trunc
        (located a l to p u q)
        (λj.
          match j {
            MkPieceWitness ws e ok count ↦
              trunc_intro (MkPieceWitness a l to p u q ws e ok (change ws count))
          })
        h

theorem within_step
      (a : Type) (n : Nat) (ws : List (List a))
    : next_count a (within a n) ws → within a (Suc n) ws =
  match ws {
    Nil ↦ λbad. absurd bad;
    Cons _ _ ↦ λok. ok
  }

theorem bounded_sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (room : Nat)
    : (p : Option a)
      → (u : List a)
      → (q : Option a)
      → form a c has word (up_to c r room) p u q
      → located a (form a c has word r) (within a room) p u q =
  match room {
    Zero ↦ λp. λu. λq. located_empty a (form a c has word r) (within a Zero) p u q Proved;
    Suc n ↦
      λp.
        λu.
          λq.
            let
              l : Option a → List a → Option a → Omega = form a c has word r;
              k : Option a → List a → Option a → Omega = form a c has word (up_to c r n)
            in
              λh.
                use_or
                  (Equal (List a) u (Nil a))
                  (‖ Joined a l k p u q ‖)
                  (located a l (within a (Suc n)) p u q)
                  h
                  (located_empty a l (within a (Suc n)) p u q Proved)
                  (λjoined.
                    recount
                      a
                      l
                      (next_count a (within a n))
                      (within a (Suc n))
                      p
                      u
                      q
                      (within_step a n)
                      (joined_step
                        a
                        l
                        (within a n)
                        k
                        p
                        u
                        q
                        (λp1. λv. bounded_sound a c has word r n p1 v q)
                        joined))
  }

fn empty_or_join
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (k : Option a → List a → Option a → Omega)
      (p : Option a)
      (u : List a)
      (q : Option a)
    : Omega =
  ‖ Or (Equal (List a) u (Nil a)) (‖ Joined a l k p u q ‖) ‖

theorem bounded_zero
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (p : Option a)
      (u : List a)
      (q : Option a)
      (ws : List (List a))
    : Equal (List a) (list_concat a ws) u → within a Zero ws → Equal (List a) u (Nil a) =
  match ws {
    Nil ↦ λe. λh. sym (List a) (Nil a) u e;
    Cons _ _ ↦ λe. λh. absurd h
  }

theorem bounded_branch
      (a : Type)
      (l : Option a → List a → Option a → Omega)
      (k : Option a → List a → Option a → Omega)
      (n : Nat)
      (p : Option a)
      (u : List a)
      (q : Option a)
      (ws : List (List a))
    : ((p1 : Option a) → (v : List a) → located a l (within a n) p1 v q → k p1 v q)
      → Equal (List a) (list_concat a ws) u
      → repeat_chain a l p ws q
      → within a (Suc n) ws
      → empty_or_join a l k p u q =
  match ws {
    Nil ↦
      λf.
        λe.
          λh.
            λcount.
              trunc_intro
                (Inl
                  (Equal (List a) u (Nil a))
                  (‖ Joined a l k p u q ‖)
                  (sym (List a) (Nil a) u e));
    Cons head tail ↦
      λf.
        λe.
          λh.
            λcount.
              trunc_intro
                (Inr
                  (Equal (List a) u (Nil a))
                  (‖ Joined a l k p u q ‖)
                  (pieces_cut a l (within a n) k p u q (Cons (List a) head tail) f e h count))
  }

theorem bounded_complete
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (room : Nat)
    : (p : Option a)
      → (u : List a)
      → (q : Option a)
      → located a (form a c has word r) (within a room) p u q
      → form a c has word (up_to c r room) p u q =
  match room {
    Zero ↦
      λp.
        λu.
          λq.
            λh.
              elim_trunc
                (Equal (List a) u (Nil a))
                (λj.
                  match j {
                    MkPieceWitness ws e ok count ↦
                      bounded_zero a (form a c has word r) p u q ws e count
                  })
                h;
    Suc n ↦
      λp.
        λu.
          λq.
            let
              l : Option a → List a → Option a → Omega = form a c has word r;
              k : Option a → List a → Option a → Omega = form a c has word (up_to c r n)
            in
              λh.
                elim_trunc
                  (empty_or_join a l k p u q)
                  (λj.
                    match j {
                      MkPieceWitness ws e ok count ↦
                        bounded_branch
                          a
                          l
                          k
                          n
                          p
                          u
                          q
                          ws
                          (λp1. λv. bounded_complete a c has word r n p1 v q)
                          e
                          ok
                          count
                    })
                  h
  }

theorem optional_sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (extra : Option Nat)
    : (p : Option a)
      → (u : List a)
      → (q : Option a)
      → form a c has word (interval c r Zero extra) p u q
      → located a (form a c has word r) (interval_count a Zero extra) p u q =
  match extra {
    None ↦
      λp.
        λu.
          λq.
            λh.
              let l : Option a → List a → Option a → Omega =
                form a c has word r
              in
                elim_trunc
                  (located a l (interval_count a Zero (None Nat)) p u q)
                  (λj.
                    match j {
                      MkRepeated ws e ok ↦
                        trunc_intro
                          (MkPieceWitness
                            a
                            l
                            (interval_count a Zero (None Nat))
                            p
                            u
                            q
                            ws
                            e
                            ok
                            Proved)
                    })
                  h;
    Some n ↦ bounded_sound a c has word r n
  }

theorem optional_complete
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (extra : Option Nat)
    : (p : Option a)
      → (u : List a)
      → (q : Option a)
      → located a (form a c has word r) (interval_count a Zero extra) p u q
      → form a c has word (interval c r Zero extra) p u q =
  match extra {
    None ↦
      λp.
        λu.
          λq.
            λh.
              let l : Option a → List a → Option a → Omega =
                form a c has word r
              in
                elim_trunc
                  (‖ Repeated a l p u q ‖)
                  (λj.
                    match j {
                      MkPieceWitness ws e ok count ↦ trunc_intro (MkRepeated a l p u q ws e ok)
                    })
                  h;
    Some n ↦ bounded_complete a c has word r n
  }

theorem interval_to_witness
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (lower : Nat)
      (extra : Option Nat)
    : (p : Option a)
      → (u : List a)
      → (q : Option a)
      → form a c has word (interval c r lower extra) p u q
      → located a (form a c has word r) (interval_count a lower extra) p u q =
  match lower {
    Zero ↦ optional_sound a c has word r extra;
    Suc m ↦
      λp.
        λu.
          λq.
            joined_step
              a
              (form a c has word r)
              (interval_count a m extra)
              (form a c has word (interval c r m extra))
              p
              u
              q
              (λp1. λv. interval_to_witness a c has word r m extra p1 v q)
  }

theorem interval_from_witness
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (lower : Nat)
      (extra : Option Nat)
    : (p : Option a)
      → (u : List a)
      → (q : Option a)
      → located a (form a c has word r) (interval_count a lower extra) p u q
      → form a c has word (interval c r lower extra) p u q =
  match lower {
    Zero ↦ optional_complete a c has word r extra;
    Suc m ↦
      λp.
        λu.
          λq.
            located_cut
              a
              (form a c has word r)
              (interval_count a m extra)
              (form a c has word (interval c r m extra))
              p
              u
              q
              (λp1. λv. interval_from_witness a c has word r m extra p1 v q)
  }

pub theorem interval_sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (lower : Nat)
      (extra : Option Nat)
      (p : Option a)
      (u : List a)
      (q : Option a)
    : found_lang a c has word (interval c r lower extra) p u q
      → ‖ IntervalPieces a (found_lang a c has word r) lower extra p u q ‖ =
  λh.
    elim_trunc
      (‖ IntervalPieces a (found_lang a c has word r) lower extra p u q ‖)
      (λj.
        match j {
          MkPieceWitness ws e ok count ↦
            trunc_intro
              (MkIntervalPieces a (found_lang a c has word r) lower extra p u q ws e ok count)
        })
      (interval_to_witness a c has word r lower extra p u q h)

pub theorem interval_complete
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (word : a → Bool)
      (r : Regex (Item c))
      (lower : Nat)
      (extra : Option Nat)
      (p : Option a)
      (u : List a)
      (q : Option a)
    : ‖ IntervalPieces a (found_lang a c has word r) lower extra p u q ‖
      → found_lang a c has word (interval c r lower extra) p u q =
  λh.
    interval_from_witness
      a
      c
      has
      word
      r
      lower
      extra
      p
      u
      q
      (elim_trunc
        (located a (form a c has word r) (interval_count a lower extra) p u q)
        (λj.
          match j {
            MkIntervalPieces ws e ok count ↦
              trunc_intro
                (MkPieceWitness
                  a
                  (form a c has word r)
                  (interval_count a lower extra)
                  p
                  u
                  q
                  ws
                  e
                  ok
                  count)
          })
        h)
```

## 5. Design notes

The byte dialect is C-locale only. Back-references give a named error.
Finite bounds above 255 and expansions above 4,096 atoms are refused before
emission; GNU's numeric limit is 32,767.
Error precedence is defined by this parser, not by GNU's implementation.

## 6. References

- [POSIX Base Definitions, chapter 9][posix-regex] — orientation to the
  byte-pattern forms.
- [Chapter 98](../../../../spec/50-stdlib/98-basic-regex.md) — normative
  contract and divergences.

[posix-regex]: https://pubs.opengroup.org/onlinepubs/9799919799/basedefs/V1_chap09.html

## 7. Trust & derivation

The matcher and proofs use the checked `Regex` package, structural list
recursion, and the existing lawful UInt8 equality. No axiom, foreign
declaration, or new trusted identity is introduced. The package does not
hide any trust inherited from its providers. The
[seed](../../../../conformance/stdlib/text/seed-basic-regex.md) pins parser,
search, diagnostic and limit rows.
