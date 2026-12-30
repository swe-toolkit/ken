# The patterns of the shell

`Data.Text.ShellPattern` says whether a name fits a pattern such as `*.gz`,
`file?` or `[a-z]*`, as the C library's `fnmatch` does for the C locale. [A few
unusual lists](#lists-with-another-answer-than-in-c) get another answer.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

Many tools take a pattern where they expect names: the files that a listing
leaves out, or the terminals for which a setting is meant. Users know these
patterns from the shell, so each tool should read them alike. A simple reader
that tries every length for each `*` may need years for a pattern with twenty of
them. This one needs the length of the pattern times that of the name.

## Definition

| Piece of a pattern | Fits |
|---|---|
| `*` | any octets, also none |
| `?` | one octet |
| `[...]` | one octet of the list |
| `\` and an octet | that octet |
| any other octet | itself |

`fits` compares octets, so one letter that takes two octets in UTF-8 counts as
two. The caller chooses what a dot at the start of a name needs. For the names
of files the shell asks that the pattern begins with a dot too, so that `*`
leaves hidden files out. Other names have no such rule.

`read_pattern` takes the pattern apart, and `ends_that_fit` goes through its
pieces from the last to the first. For each end of the name it says whether the
pieces so far fit it.

```ken
import Core.Classes.LawfulClasses
  (IsTrue,
    Ord_instance_Int,
    bool_and,
    bool_not,
    bool_or,
    bytes_deceq_eq,
    or_left,
    uint8_to_int_injective)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (filter, list_append, map)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add)

-- Whether a dot at the start of a name fits only a dot that stands at the start of the pattern.

pub data LeadingDot = OnlyByDot | ByAnyPiece

export OnlyByDot, ByAnyPiece

pub fn fits (dot : LeadingDot) (pattern : List UInt8) (name : List UInt8) : Bool =
  unless
    (is_left_out dot pattern name)
    (first_answer (ends_that_fit (read_pattern pattern) name))

fn unless (left_out : Bool) (answer : Bool) : Bool =
  match left_out {
    True ↦ False;
    False ↦ answer
  }

fn is_left_out (dot : LeadingDot) (pattern : List UInt8) (name : List UInt8) : Bool =
  match dot {
    ByAnyPiece ↦ False;
    OnlyByDot ↦ bool_and (is_dot name) (bool_not (is_dot (after_backslash pattern)))
  }

fn is_dot (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first _ ↦
      match first {
        46 ↦ True;
        _ ↦ False
      }
  }

-- What an octet means outside a list.
data Meaning = ManyOctets | SomeOctet | Escape | OpensList | Itself

fn meaning_of (octet : UInt8) : Meaning =
  match octet {
    42 ↦ ManyOctets;
    63 ↦ SomeOctet;
    92 ↦ Escape;
    91 ↦ OpensList;
    _ ↦ Itself
  }

fn after_backslash (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons first rest ↦ without_escape (meaning_of first) octets rest
  }

fn without_escape (meaning : Meaning) (octets : List UInt8) (rest : List UInt8) : List UInt8 =
  match meaning {
    Escape ↦ rest;
    ManyOctets ↦ octets;
    SomeOctet ↦ octets;
    OpensList ↦ octets;
    Itself ↦ octets
  }

-- A piece of a pattern: any octets, one octet that the list allows or forbids, or nothing at
-- all.
data Piece = AnyOctets | OneOctet Bool (List Range) | NoOctet

-- The octets from the first to the last number.
data Range = MkRange Int Int

-- One answer for the whole name, one for the name without its first octet, and so on to the
-- empty end.
fn ends_that_fit (pieces : List Piece) (name : List UInt8) : List Bool =
  match pieces {
    Nil ↦ only_the_empty name;
    Cons piece rest ↦ with_piece piece name (ends_that_fit rest name)
  }

fn with_piece (piece : Piece) (name : List UInt8) (later : List Bool) : List Bool =
  match piece {
    AnyOctets ↦ this_or_later later;
    NoOctet ↦ map Bool Bool never later;
    OneOctet allowed ranges ↦ one_then allowed ranges name later
  }

fn never (_answer : Bool) : Bool = False

fn only_the_empty (name : List UInt8) : List Bool =
  match name {
    Nil ↦ Cons Bool True (Nil Bool);
    Cons _ rest ↦ Cons Bool False (only_the_empty rest)
  }

fn this_or_later (answers : List Bool) : List Bool =
  match answers {
    Nil ↦ Nil Bool;
    Cons first rest ↦
      let later : List Bool =
        this_or_later rest
      in
        Cons Bool (bool_or first (first_answer later)) later
  }

fn one_then
      (allowed : Bool) (ranges : List Range) (name : List UInt8) (later : List Bool)
    : List Bool =
  match name {
    Nil ↦ Cons Bool False (Nil Bool);
    Cons first rest ↦
      match later {
        Nil ↦ Nil Bool;
        Cons _ after ↦
          Cons
            Bool
            (bool_and (first_answer after) (is_allowed allowed ranges (uint8_to_int first)))
            (one_then allowed ranges rest after)
      }
  }

fn first_answer (answers : List Bool) : Bool =
  match answers {
    Nil ↦ False;
    Cons first _ ↦ first
  }

fn is_allowed (allowed : Bool) (ranges : List Range) (octet : Int) : Bool =
  match allowed {
    True ↦ in_ranges ranges octet;
    False ↦ bool_not (in_ranges ranges octet)
  }

fn in_ranges (ranges : List Range) (octet : Int) : Bool =
  match ranges {
    Nil ↦ False;
    Cons first rest ↦
      match first {
        MkRange from to ↦
          bool_or (bool_and (leq_int from octet) (leq_int octet to)) (in_ranges rest octet)
      }
  }
```

A `[` begins a list only if a `]` ends it. Otherwise it stands for itself. A `]`
or a `-` at the start of the list stands for itself too, `!` or `^` before it
all turns the list round, and `[:alpha:]` and the like name a kind of octet. A
pattern with a kind that does not exist fits nothing. Neither does one that ends
in a single `\`, or in `[=` where a member of a list begins, or that has a `[.`
there without one octet and `.]` behind it.

```ken
fn read_pattern (octets : List UInt8) : List Piece = read_pieces Zero octets

-- `skip` is how many octets have been read already, as part of the piece before.
fn read_pieces (skip : Nat) (octets : List UInt8) : List Piece =
  match octets {
    Nil ↦ Nil Piece;
    Cons first rest ↦
      match skip {
        Suc fewer ↦ read_pieces fewer rest;
        Zero ↦
          match read_piece (meaning_of first) first rest {
            MkRead piece used ↦ Cons Piece piece (read_pieces used rest)
          }
      }
  }

-- A piece, and how many octets it takes after its first.
data Read = MkRead Piece Nat

fn read_piece (meaning : Meaning) (first : UInt8) (rest : List UInt8) : Read =
  match meaning {
    ManyOctets ↦ MkRead AnyOctets Zero;
    SomeOctet ↦ MkRead (OneOctet False (Nil Range)) Zero;
    Escape ↦
      match rest {
        Nil ↦ MkRead NoOctet Zero;
        Cons itself _ ↦ MkRead (exactly itself) once
      };
    OpensList ↦
      match read_list rest {
        NoList ↦ MkRead (exactly first) Zero;
        BadList ↦ MkRead NoOctet Zero;
        AList allowed ranges used ↦ MkRead (OneOctet allowed ranges) used
      };
    Itself ↦ MkRead (exactly first) Zero
  }

fn exactly (octet : UInt8) : Piece = OneOctet True (Cons Range (only octet) (Nil Range))

fn only (octet : UInt8) : Range = let code : Int = uint8_to_int octet in MkRange code code

-- A list and how many octets it takes after the `[`, no list at all, or one that makes the
-- pattern fit nothing.
data ListRead = NoList | BadList | AList Bool (List Range) Nat

fn read_list (octets : List UInt8) : ListRead =
  match octets {
    Nil ↦ NoList;
    Cons first rest ↦
      match first {
        33 ↦ read_members False True (Nil Range) once Zero rest;
        94 ↦ read_members False True (Nil Range) once Zero rest;
        _ ↦ read_members True True (Nil Range) Zero Zero octets
      }
  }

-- `used` counts the octets so far, and `skip` those that belong to the member before.
fn read_members
      (allowed : Bool)
      (at_start : Bool)
      (ranges : List Range)
      (used : Nat)
      (skip : Nat)
      (octets : List UInt8)
    : ListRead =
  match octets {
    Nil ↦ NoList;
    Cons first rest ↦
      match skip {
        Suc fewer ↦ read_members allowed at_start ranges (Suc used) fewer rest;
        Zero ↦
          match bool_and (is_code 93 first) (bool_not at_start) {
            True ↦ AList allowed ranges (Suc used);
            False ↦
              match read_member first rest {
                BadMember ↦ BadList;
                MkMember more behind ↦
                  read_members
                    allowed
                    False
                    (list_append Range more ranges)
                    (Suc used)
                    behind
                    rest
              }
          }
      }
  }

fn is_code (code : Int) (octet : UInt8) : Bool = eq_int (uint8_to_int octet) code

-- The octets that a member stands for, and how many octets it takes after its first.
data Member = MkMember (List Range) Nat | BadMember

fn read_member (first : UInt8) (rest : List UInt8) : Member =
  match read_atom True first rest {
    BadAtom ↦ BadMember;
    AKind ranges used ↦ MkMember ranges used;
    AnOctet from used ↦
      match end_of_range (without used rest) {
        None ↦ MkMember (Cons Range (only from) (Nil Range)) used;
        Some end ↦
          match end {
            BadAtom ↦ BadMember;
            AKind _ _ ↦ BadMember;
            AnOctet to more ↦
              MkMember
                (Cons Range (MkRange (uint8_to_int from) (uint8_to_int to)) (Nil Range))
                (add (Suc (Suc used)) more)
          }
      }
  }

const once : Nat = Suc Zero

const four : Nat = Suc (Suc (Suc once))

fn without (count : Nat) (octets : List UInt8) : List UInt8 =
  match count {
    Zero ↦ octets;
    Suc fewer ↦
      match octets {
        Nil ↦ octets;
        Cons _ rest ↦ without fewer rest
      }
  }

-- What stands after a `-`, unless that is the end of the list.
fn end_of_range (octets : List UInt8) : Option Atom =
  match octets {
    Nil ↦ None Atom;
    Cons dash rest ↦
      match rest {
        Nil ↦ None Atom;
        Cons first more ↦
          match bool_and (is_code 45 dash) (bool_not (is_code 93 first)) {
            False ↦ None Atom;
            True ↦ Some Atom (read_atom False first more)
          }
      }
  }

-- One octet, or a kind of octet, and how many octets it takes after its first.
data Atom = AnOctet UInt8 Nat | AKind (List Range) Nat | BadAtom

-- `kinds`: whether `[:digit:]` and `[=a=]` may stand here.
fn read_atom (kinds : Bool) (first : UInt8) (rest : List UInt8) : Atom =
  match first {
    92 ↦
      match rest {
        Nil ↦ BadAtom;
        Cons itself _ ↦ AnOctet itself once
      };
    91 ↦
      match rest {
        Nil ↦ AnOctet first Zero;
        Cons second more ↦
          match second {
            46 ↦ read_symbol more;
            58 ↦
              match kinds {
                True ↦ read_kind (list_to_bytes more);
                False ↦ AnOctet first Zero
              };
            61 ↦
              match kinds {
                True ↦ read_equals more;
                False ↦ AnOctet first Zero
              };
            _ ↦ AnOctet first Zero
          }
      };
    _ ↦ AnOctet first Zero
  }

-- `[.-.]` stands for the octet in it.
fn read_symbol (octets : List UInt8) : Atom =
  match octets {
    Nil ↦ BadAtom;
    Cons itself rest ↦
      match closes 46 rest {
        True ↦ AnOctet itself four;
        False ↦ BadAtom
      }
  }

fn read_equals (octets : List UInt8) : Atom =
  match octets {
    Nil ↦ BadAtom;
    Cons itself rest ↦
      match closes 61 rest {
        True ↦ AKind (Cons Range (only itself) (Nil Range)) four;
        False ↦ AnOctet (91 : UInt8) Zero
      }
  }

fn closes (sign : Int) (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first rest ↦
      match rest {
        Nil ↦ False;
        Cons second _ ↦ bool_and (is_code sign first) (is_code 93 second)
      }
  }

data NamedKind = MkNamedKind Bytes (List Range)

fn read_kind (text : Bytes) : Atom =
  match filter NamedKind (names_kind text) named_kinds {
    Cons found _ ↦
      match found {
        MkNamedKind name ranges ↦ AKind ranges (Suc (length UInt8 (bytes_to_list name)))
      };
    Nil ↦
      match ends_a_name (bytes_to_list text) {
        True ↦ BadAtom;
        False ↦ AnOctet (91 : UInt8) Zero
      }
  }

fn names_kind (text : Bytes) (kind : NamedKind) : Bool =
  match kind {
    MkNamedKind name _ ↦ starts_with name text
  }

fn starts_with (start : Bytes) (whole : Bytes) : Bool =
  match bytes_slice whole 0 (bytes_length start) {
    None ↦ False;
    Some found ↦ bytes_deceq_eq found start
  }

-- Whether small letters and then `:]` come first.
fn ends_a_name (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first rest ↦
      match in_ranges (Cons Range small_letters (Nil Range)) (uint8_to_int first) {
        True ↦ ends_a_name rest;
        False ↦ closes 58 octets
      }
  }

const small_letters : Range = MkRange 97 122

const capitals : Range = MkRange 65 90

const digits : Range = MkRange 48 57

fn ranges_2 (a : Range) (b : Range) : List Range = Cons Range a (Cons Range b (Nil Range))

const named_kinds : List NamedKind =
  Cons NamedKind (MkNamedKind b"alpha:]" (ranges_2 small_letters capitals))
  (Cons NamedKind (MkNamedKind b"digit:]" (Cons Range digits (Nil Range)))
  (Cons NamedKind (MkNamedKind b"alnum:]" (Cons Range digits (ranges_2 small_letters capitals)))
  (Cons NamedKind (MkNamedKind b"upper:]" (Cons Range capitals (Nil Range)))
  (Cons NamedKind (MkNamedKind b"lower:]" (Cons Range small_letters (Nil Range)))
  (Cons NamedKind (MkNamedKind b"space:]" (ranges_2 (MkRange 9 13) (MkRange 32 32)))
  (Cons NamedKind (MkNamedKind b"blank:]" (ranges_2 (MkRange 9 9) (MkRange 32 32)))
  (Cons
    NamedKind
    (MkNamedKind
      b"punct:]"
      (list_append
        Range
        (ranges_2 (MkRange 33 47) (MkRange 58 64))
        (ranges_2 (MkRange 91 96) (MkRange 123 126))))
  (Cons NamedKind (MkNamedKind b"print:]" (Cons Range (MkRange 32 126) (Nil Range)))
  (Cons NamedKind (MkNamedKind b"graph:]" (Cons Range (MkRange 33 126) (Nil Range)))
  (Cons NamedKind (MkNamedKind b"cntrl:]" (ranges_2 (MkRange 0 31) (MkRange 127 127)))
  (Cons
    NamedKind
    (MkNamedKind b"xdigit:]" (Cons Range digits (ranges_2 (MkRange 97 102) (MkRange 65 70))))
  (Nil NamedKind))))))))))))
```

## Using it

`fits` takes lists of octets, as `bytes_to_list` gives them, since a caller
often tries many patterns on one name.

```ken example
fn is_ignored (pattern : Bytes) (file : Bytes) : Bool =
  fits OnlyByDot (bytes_to_list pattern) (bytes_to_list file)

fn is_meant (pattern : Bytes) (terminal : Bytes) : Bool =
  fits ByAnyPiece (bytes_to_list pattern) (bytes_to_list terminal)
```

| Call | Answer |
|---|---|
| `is_ignored b"*" b".profile"` | `False` |
| `is_ignored b".*" b".profile"` | `True` |
| `is_meant b"*" b".profile"` | `True` |
| `is_ignored b"[!0-9]*.gz" b"song.gz"` | `True` |
| `is_ignored b"[!0-9]*.gz" b"7.gz"` | `False` |

## Laws & proofs

A pattern without `*`, `?`, `[` and `\` is `plain`. It fits the name that is
written the same, and no other. `*` fits every name, unless the caller keeps
names with a dot at the start out.

```ken
pub fn is_plain (pattern : List UInt8) : Bool =
  match pattern {
    Nil ↦ True;
    Cons first rest ↦ bool_and (is_itself (meaning_of first)) (is_plain rest)
  }

fn is_itself (meaning : Meaning) : Bool =
  match meaning {
    Itself ↦ True;
    ManyOctets ↦ False;
    SomeOctet ↦ False;
    Escape ↦ False;
    OpensList ↦ False
  }
```

First, the pieces of a plain pattern are its octets.

```ken
fn go_on (rest : List UInt8) (read : Read) : List Piece =
  match read {
    MkRead piece used ↦ Cons Piece piece (read_pieces used rest)
  }

theorem plain_piece_case
      (meaning : Meaning) (first : UInt8) (rest : List UInt8)
    : IsTrue (is_itself meaning)
      → Equal Read (read_piece meaning first rest) (MkRead (exactly first) Zero) =
  match meaning {
    Itself ↦ λ_. Refl;
    ManyOctets ↦ λno. absurd no;
    SomeOctet ↦ λno. absurd no;
    Escape ↦ λno. absurd no;
    OpensList ↦ λno. absurd no
  }

theorem plain_pieces
      (pattern : List UInt8)
    : IsTrue (is_plain pattern)
      → Equal (List Piece) (read_pattern pattern) (map UInt8 Piece exactly pattern) =
  match pattern {
    Nil ↦ λ_. Proved;
    Cons first rest ↦
      λplain.
        trans
          (List Piece)
          (go_on rest (read_piece (meaning_of first) first rest))
          (Cons Piece (exactly first) (read_pattern rest))
          (Cons Piece (exactly first) (map UInt8 Piece exactly rest))
          (cong
            Read
            (List Piece)
            (read_piece (meaning_of first) first rest)
            (MkRead (exactly first) Zero)
            (go_on rest)
            (plain_piece_case
              (meaning_of first)
              first
              rest
              ((proof left for bool_and) (is_itself (meaning_of first)) (is_plain rest) plain)))
          (cong
            (List Piece)
            (List Piece)
            (read_pattern rest)
            (map UInt8 Piece exactly rest)
            (Cons Piece (exactly first))
            (plain_pieces
              rest
              ((proof right for bool_and)
                (is_itself (meaning_of first))
                (is_plain rest)
                plain)))
  }
```

The answers for a name are one answer, and then the answers for the name without
its first octet. That holds for each piece, and so for all of them.

```ken
theorem answers_step_case
      (piece : Piece) (first : UInt8) (rest : List UInt8) (answer : Bool) (later : List Bool)
    : Equal
        (List Bool)
        (with_piece piece (Cons UInt8 first rest) (Cons Bool answer later))
        (Cons
          Bool
          (first_answer (with_piece piece (Cons UInt8 first rest) (Cons Bool answer later)))
          (with_piece piece rest later)) =
  match piece {
    AnyOctets ↦ Refl;
    NoOctet ↦ Refl;
    OneOctet allowed ranges ↦ Refl
  }

fn answered (later : List Bool) (answers : List Bool) : List Bool =
  Cons Bool (first_answer answers) later

theorem answers_step
      (pieces : List Piece) (first : UInt8) (rest : List UInt8)
    : Equal
        (List Bool)
        (ends_that_fit pieces (Cons UInt8 first rest))
        (Cons
          Bool
          (first_answer (ends_that_fit pieces (Cons UInt8 first rest)))
          (ends_that_fit pieces rest)) =
  match pieces {
    Nil ↦ Refl;
    Cons piece more ↦
      let
        name : List UInt8 = Cons UInt8 first rest;
        behind : List Bool = ends_that_fit more rest;
        found : List Bool = ends_that_fit more name;
        split : List Bool = Cons Bool (first_answer found) behind;
        same : Equal (List Bool) (with_piece piece name found) (with_piece piece name split) =
          cong
            (List Bool)
            (List Bool)
            found
            split
            (with_piece piece name)
            (answers_step more first rest)
      in
        trans
          (List Bool)
          (with_piece piece name found)
          (with_piece piece name split)
          (answered (with_piece piece rest behind) (with_piece piece name found))
          same
          (trans
            (List Bool)
            (with_piece piece name split)
            (answered (with_piece piece rest behind) (with_piece piece name split))
            (answered (with_piece piece rest behind) (with_piece piece name found))
            (answers_step_case piece first rest (first_answer found) behind)
            (cong
              (List Bool)
              (List Bool)
              (with_piece piece name split)
              (with_piece piece name found)
              (answered (with_piece piece rest behind))
              (sym
                (List Bool)
                (with_piece piece name found)
                (with_piece piece name split)
                same)))
  }
```

So a plain pattern is compared with a name octet by octet.

```ken
fn plain_fits (pattern : List UInt8) (name : List UInt8) : Bool =
  first_answer (ends_that_fit (map UInt8 Piece exactly pattern) name)

fn same_octet (octet : UInt8) (other : UInt8) : Bool =
  is_allowed True (Cons Range (only octet) (Nil Range)) (uint8_to_int other)

theorem plain_fits_step
      (octet : UInt8) (pattern : List UInt8) (first : UInt8) (rest : List UInt8)
    : Equal Bool
        (plain_fits (Cons UInt8 octet pattern) (Cons UInt8 first rest))
        (bool_and (plain_fits pattern rest) (same_octet octet first)) =
  cong
    (List Bool)
    Bool
    (ends_that_fit (map UInt8 Piece exactly pattern) (Cons UInt8 first rest))
    (Cons
      Bool
      (plain_fits pattern (Cons UInt8 first rest))
      (ends_that_fit (map UInt8 Piece exactly pattern) rest))
    (λlater. first_answer (with_piece (exactly octet) (Cons UInt8 first rest) later))
    (answers_step (map UInt8 Piece exactly pattern) first rest)

theorem same_octet_itself (octet : UInt8) : IsTrue (same_octet octet octet) =
  let code : Int =
    uint8_to_int octet
  in
    or_left
      (bool_and (leq_int code code) (leq_int code code))
      False
      ((proof intro for bool_and)
        (leq_int code code)
        (leq_int code code)
        ((Ord_instance_Int).refl code)
        ((Ord_instance_Int).refl code))

theorem or_false_case (one : Bool) : IsTrue (bool_or one False) → IsTrue one =
  match one {
    True ↦ λ_. Proved;
    False ↦ λno. absurd no
  }

theorem same_octet_only
      (octet : UInt8) (other : UInt8) (same : IsTrue (same_octet octet other))
    : Equal UInt8 octet other =
  let
    a : Int = uint8_to_int octet;
    b : Int = uint8_to_int other;
    both : IsTrue (bool_and (leq_int a b) (leq_int b a)) =
      or_false_case (bool_and (leq_int a b) (leq_int b a)) same
  in
    uint8_to_int_injective
      octet
      other
      ((Ord_instance_Int).antisym
        a
        b
        ((proof left for bool_and) (leq_int a b) (leq_int b a) both)
        ((proof right for bool_and) (leq_int a b) (leq_int b a) both))

theorem plain_fits_itself (pattern : List UInt8) : IsTrue (plain_fits pattern pattern) =
  match pattern {
    Nil ↦ Proved;
    Cons octet rest ↦
      trans
        Bool
        (plain_fits (Cons UInt8 octet rest) (Cons UInt8 octet rest))
        (bool_and (plain_fits rest rest) (same_octet octet octet))
        True
        (plain_fits_step octet rest octet rest)
        ((proof intro for bool_and)
          (plain_fits rest rest)
          (same_octet octet octet)
          (plain_fits_itself rest)
          (same_octet_itself octet))
  }

theorem plain_fits_no_other
      (pattern : List UInt8)
    : (name : List UInt8) → IsTrue (plain_fits pattern name) → Equal (List UInt8) pattern name =
  match pattern {
    Nil ↦
      λname.
        match name {
          Nil ↦ λ_. Proved;
          Cons _ _ ↦ λno. absurd no
        };
    Cons octet rest ↦
      λname.
        match name {
          Nil ↦ λno. absurd no;
          Cons first more ↦
            λfit.
              let
                both : IsTrue (bool_and (plain_fits rest more) (same_octet octet first)) =
                  trans
                    Bool
                    (bool_and (plain_fits rest more) (same_octet octet first))
                    (plain_fits (Cons UInt8 octet rest) (Cons UInt8 first more))
                    True
                    (sym
                      Bool
                      (plain_fits (Cons UInt8 octet rest) (Cons UInt8 first more))
                      (bool_and (plain_fits rest more) (same_octet octet first))
                      (plain_fits_step octet rest first more))
                    fit;
                same_first : Equal UInt8 octet first =
                  same_octet_only
                    octet
                    first
                    ((proof right for bool_and)
                      (plain_fits rest more)
                      (same_octet octet first)
                      both);
                same_rest : Equal (List UInt8) rest more =
                  plain_fits_no_other
                    rest
                    more
                    ((proof left for bool_and)
                      (plain_fits rest more)
                      (same_octet octet first)
                      both)
              in
                trans
                  (List UInt8)
                  (Cons UInt8 octet rest)
                  (Cons UInt8 first rest)
                  (Cons UInt8 first more)
                  (cong UInt8 (List UInt8) octet first (λhead. Cons UInt8 head rest) same_first)
                  (cong (List UInt8) (List UInt8) rest more (Cons UInt8 first) same_rest)
        }
  }
```

The rule for a dot leaves no name out that begins as the pattern does.

```ken
theorem not_left_out_case (dot : Bool) : Equal Bool (bool_and dot (bool_not dot)) False =
  match dot {
    True ↦ Proved;
    False ↦ Proved
  }

theorem no_escape_case
      (meaning : Meaning) (octets : List UInt8) (rest : List UInt8)
    : IsTrue (is_itself meaning)
      → Equal (List UInt8) (without_escape meaning octets rest) octets =
  match meaning {
    Itself ↦ λ_. Refl;
    ManyOctets ↦ λno. absurd no;
    SomeOctet ↦ λno. absurd no;
    Escape ↦ λno. absurd no;
    OpensList ↦ λno. absurd no
  }

theorem plain_after_backslash
      (pattern : List UInt8)
    : IsTrue (is_plain pattern) → Equal (List UInt8) (after_backslash pattern) pattern =
  match pattern {
    Nil ↦ λ_. Proved;
    Cons first rest ↦
      λplain.
        no_escape_case
          (meaning_of first)
          (Cons UInt8 first rest)
          rest
          ((proof left for bool_and) (is_itself (meaning_of first)) (is_plain rest) plain)
  }

theorem plain_is_not_left_out
      (dot : LeadingDot) (pattern : List UInt8)
    : IsTrue (is_plain pattern) → Equal Bool (is_left_out dot pattern pattern) False =
  match dot {
    ByAnyPiece ↦ λ_. Proved;
    OnlyByDot ↦
      λplain.
        trans
          Bool
          (is_left_out OnlyByDot pattern pattern)
          (bool_and (is_dot pattern) (bool_not (is_dot pattern)))
          False
          (cong
            (List UInt8)
            Bool
            (after_backslash pattern)
            pattern
            (λlater. bool_and (is_dot pattern) (bool_not (is_dot later)))
            (plain_after_backslash pattern plain))
          (not_left_out_case (is_dot pattern))
  }

theorem unless_elim_case
      (left_out : Bool) (answer : Bool)
    : IsTrue (unless left_out answer) → IsTrue answer =
  match left_out {
    True ↦ λno. absurd no;
    False ↦ λyes. yes
  }

theorem fits_as_plain
      (pattern : List UInt8) (name : List UInt8) (plain : IsTrue (is_plain pattern))
    : Equal Bool
        (first_answer (ends_that_fit (read_pattern pattern) name))
        (plain_fits pattern name) =
  cong
    (List Piece)
    Bool
    (read_pattern pattern)
    (map UInt8 Piece exactly pattern)
    (λpieces. first_answer (ends_that_fit pieces name))
    (plain_pieces pattern plain)
```

These are the laws of `fits`.

```ken
pub proof fits_itself for fits
      (dot : LeadingDot) (pattern : List UInt8) (plain : IsTrue (is_plain pattern))
    : IsTrue (fits dot pattern pattern) =
  let answer : Bool =
    first_answer (ends_that_fit (read_pattern pattern) pattern)
  in
    trans
      Bool
      (unless (is_left_out dot pattern pattern) answer)
      answer
      True
      (cong
        Bool
        Bool
        (is_left_out dot pattern pattern)
        False
        (λleft_out. unless left_out answer)
        (plain_is_not_left_out dot pattern plain))
      (trans
        Bool
        answer
        (plain_fits pattern pattern)
        True
        (fits_as_plain pattern pattern plain)
        (plain_fits_itself pattern))

pub proof fits_no_other for fits
      (dot : LeadingDot)
      (pattern : List UInt8)
      (name : List UInt8)
      (plain : IsTrue (is_plain pattern))
      (fit : IsTrue (fits dot pattern name))
    : Equal (List UInt8) pattern name =
  let answer : Bool =
    first_answer (ends_that_fit (read_pattern pattern) name)
  in
    plain_fits_no_other
      pattern
      name
      (trans
        Bool
        (plain_fits pattern name)
        answer
        True
        (sym Bool answer (plain_fits pattern name) (fits_as_plain pattern name plain))
        (unless_elim_case (is_left_out dot pattern name) answer fit))

theorem any_octets_fit
      (name : List UInt8)
    : IsTrue (first_answer (this_or_later (only_the_empty name))) =
  match name {
    Nil ↦ Proved;
    Cons _ rest ↦ any_octets_fit rest
  }

pub const star : List UInt8 = Cons UInt8 (42 : UInt8) (Nil UInt8)

pub proof star_fits_all for fits (name : List UInt8) : IsTrue (fits ByAnyPiece star name) =
  any_octets_fit name
```

## Design notes

- **One pass for all `*`.** `ends_that_fit` keeps one answer for each end of the
  name. Another `*` costs one more pass over the answers. A reader that tries
  each length for each `*` multiplies the lengths instead.
- **A list that is not closed is no mistake.** `[` alone is a common name of a
  program, and a `[` without a `]` has to fit it.
- **Lists of octets, not `Bytes`.** The laws go through the pattern octet by
  octet, and the reader does so too.
- **Not here:** braces such as `{a,b}` and the pieces `+(...)` and `?(...)` of
  some shells. `fnmatch` does not know the first, and the others only as an
  extension.

### Lists with another answer than in C

The C library stops at the first member that an octet fits, and then only looks
for the end of the list. This package reads the whole list before it compares
anything. That explains the last two of these differences from GNU C library
2.41:

| List | For example | Fits here | Fits in the C library |
|---|---|---|---|
| The pattern ends in the middle of a range. | `[a-` | itself | nothing |
| The pattern ends in `[=` where a member begins. | `[[=` | nothing | itself |
| `[=` begins no kind. The C library loses the member before it. | `[a[=]` | `a`, `[` and `=` | `[` and `=` |
| A `-` stands at the end, right behind an octet in `[.` and `.]`. This list is well formed, and the C library loses that octet. | `[[.a.]-]` | `a` and `-` | `-` |
| A kind or a symbol that does not exist stands behind a member that fits. | `[a[:foo:]]` | nothing | `a` |
| `[:` or `[=` ends a range, behind a member that fits. Here the `[` ends the range, and the next `]` the list. The C library passes over a whole kind. | `[a!-[:space:]]` | `a]`, not `a` | `a`, not `a]` |

## References

- [glob (programming)](https://en.wikipedia.org/wiki/Glob_(programming)) on
  Wikipedia: where the patterns come from, and how systems differ.
- [Pattern Matching Notation](https://pubs.opengroup.org/onlinepubs/9799919799/utilities/V3_chap02.html#tag_19_14),
  The Open Group, POSIX.1-2024: the pieces of a pattern, and the rule for a dot.
- [fnmatch](https://pubs.opengroup.org/onlinepubs/9799919799/functions/fnmatch.html),
  The Open Group, POSIX.1-2024: the function of the C library.
- [Glob Matching Can Be Simple And Fast Too](https://research.swtch.com/glob),
  Russ Cox: why trying each length for each `*` takes so long.

## Trust & derivation

- **Public names:** `fits`, `LeadingDot` with `OnlyByDot` and `ByAnyPiece`,
  `is_plain`, `star`; the laws `fits::fits_itself`, `fits::fits_no_other` and
  `fits::star_fits_all`.
- **Where to look:** the pieces and the answers in
  [Definition](#definition), the laws at the end of
  [Laws & proofs](#laws--proofs).
- **Derivation:** the list functions of `Data.Collections`, and the comparisons
  of the built-in integers.
- **Trust:** the package adds no axiom. `fits_itself` uses that `leq_int` is
  reflexive. `fits_no_other` uses that it is antisymmetric, and that two octets
  with the same number are the same. `Core.Classes.LawfulClasses` states these as
  axioms.
- **Evidence:** the laws are for all patterns without special octets, and for
  `*`. What lists and kinds of octets do was compared with the C library through
  GNU `ls --ignore`, and the answers are recorded with the tests of `ls`.
- **Consumers:** `ls` for `--ignore` and `--hide`, `dircolors` for the names of
  terminals, and `Capability.Console.Terminals`.
