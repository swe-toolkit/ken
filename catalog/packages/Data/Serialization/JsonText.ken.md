# `JsonText` — JSON text over octets

Read one JSON value from body octets and render a value to compact JSON text.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A caller such as a key/value service receives body bytes, not JSON tokens.
This codec works on the same structural `Octet` as the HTTP/1 reader. Its
number leaves keep their exact RFC 8259 spellings, fractions and exponents
included, and its strings and keys keep octets rather than opaque `String`
values. It neither changes `Json` nor goes through `JsonCodec`, and it never
converts a number: `Data.Serialization.JsonNumberText` maps one number leaf
to `Json`'s numeric carrier.

## Definition

The public carrier, `read`, `render`, the law predicates and the two
number-spelling helpers come first. The octet constants, the number phase
table, the renderer's pieces and the byte scanner follow, and the completion
proofs follow the scanner. All phases, modes, slots, transition functions and
proof helpers are private.

```ken
import Protocol.Encoding.Varint (Octet, MkOctet)

import Data.Collections.Derived (list_append)

import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_or, bool_not, bool_eq)

import Core.Logic.Transport (cong, sym, trans)

pub data JsonText : Type where {
  TextNull : JsonText;
  TextBool : Bool → JsonText;
  TextNumber : List Octet → JsonText;
  TextString : List Octet → JsonText;
  TextArray : List JsonText → JsonText;
  TextObject : List (Pair (List Octet) JsonText) → JsonText
}

export TextNull, TextBool, TextNumber, TextString, TextArray, TextObject

pub data TextError : Type where {
  TextIncomplete : TextError;
  TextUnexpected : Octet → TextError
}

export TextIncomplete, TextUnexpected

pub fn read (input : List Octet) : Result TextError (Pair JsonText (List Octet)) =
  observe (scan input initial)

pub fn render (v : JsonText) : List Octet =
  match v {
    TextNull ↦ Cons Octet lower_n null_tail;
    TextBool b ↦
      match b {
        True ↦ Cons Octet lower_t true_tail;
        False ↦ Cons Octet lower_f false_tail
      };
    TextNumber ds ↦ ds;
    TextString xs ↦ quoted xs;
    TextArray xs ↦
      Cons
        Octet
        lbracket
        (match xs {
          Nil ↦ one rbracket;
          Cons h tail ↦
            list_append
              Octet
              (recursive result for h)
              (array_sep tail (recursive result for tail))
        });
    TextObject ms ↦
      Cons
        Octet
        lbrace
        (match ms {
          Nil ↦ one rbrace;
          Cons m tail ↦
            list_append
              Octet
              (quoted (pair_fst (List Octet) JsonText m))
              (Cons
                Octet
                colon
                (list_append
                  Octet
                  (recursive result for m)
                  (object_sep tail (recursive result for tail))))
        })
  }

pub fn text_well_formed (v : JsonText) : Bool =
  match v {
    TextNull ↦ True;
    TextBool b ↦ True;
    TextString s ↦ True;
    TextNumber ds ↦ number_spelling ds;
    TextArray xs ↦
      match xs {
        Nil ↦ True;
        Cons x tail ↦ bool_and (recursive result for x) (recursive result for tail)
      };
    TextObject ms ↦
      match ms {
        Nil ↦ True;
        Cons m tail ↦ bool_and (recursive result for m) (recursive result for tail)
      }
  }

pub fn text_is_composite (v : JsonText) : Bool =
  match v {
    TextArray xs ↦ True;
    TextObject ms ↦ True;
    TextNull ↦ False;
    TextBool b ↦ False;
    TextNumber ds ↦ False;
    TextString xs ↦ False
  }

pub fn text_suffix_ok (v : JsonText) (rest : List Octet) : Bool =
  match v {
    TextNumber ds ↦ number_suffix rest;
    TextNull ↦ True;
    TextBool b ↦ True;
    TextString xs ↦ True;
    TextArray xs ↦ True;
    TextObject ms ↦ True
  }

pub fn number_has_marker (spelling : List Octet) : Bool =
  match spelling {
    Nil ↦ False;
    Cons o rest ↦ bool_or (is_marker o) (number_has_marker rest)
  }

pub fn ensure_fraction (spelling : List Octet) : List Octet =
  mark_unless (number_has_marker spelling) spelling

pub theorem ensure_fraction_marked
      (spelling : List Octet)
    : Equal Bool (number_has_marker (ensure_fraction spelling)) True =
  mark_unless_marked (number_has_marker spelling) spelling Refl

const quote : Octet = MkOctet False True False False False True False False

const backslash : Octet = MkOctet False False True True True False True False

const slash : Octet = MkOctet True True True True False True False False

const lbrace : Octet = MkOctet True True False True True True True False

const rbrace : Octet = MkOctet True False True True True True True False

const lbracket : Octet = MkOctet True True False True True False True False

const rbracket : Octet = MkOctet True False True True True False True False

const colon : Octet = MkOctet False True False True True True False False

const comma : Octet = MkOctet False False True True False True False False

const dot : Octet = MkOctet False True True True False True False False

const lower_e : Octet = MkOctet True False True False False True True False

const upper_e : Octet = MkOctet True False True False False False True False

const minus : Octet = MkOctet True False True True False True False False

const plus : Octet = MkOctet True True False True False True False False

const zero : Octet = MkOctet False False False False True True False False

const blank : Octet = MkOctet False False False False False True False False

const tab : Octet = MkOctet True False False True False False False False

const lf : Octet = MkOctet False True False True False False False False

const cr : Octet = MkOctet True False True True False False False False

const bs : Octet = MkOctet False False False True False False False False

const ff : Octet = MkOctet False False True True False False False False

const lower_a : Octet = MkOctet True False False False False True True False

const lower_b : Octet = MkOctet False True False False False True True False

const lower_f : Octet = MkOctet False True True False False True True False

const lower_l : Octet = MkOctet False False True True False True True False

const lower_n : Octet = MkOctet False True True True False True True False

const lower_r : Octet = MkOctet False True False False True True True False

const lower_s : Octet = MkOctet True True False False True True True False

const lower_t : Octet = MkOctet False False True False True True True False

const lower_u : Octet = MkOctet True False True False True True True False

fn byte_eq (a : Octet) (b : Octet) : Bool =
  match a {
    MkOctet a0 a1 a2 a3 a4 a5 a6 a7 ↦
      match b {
        MkOctet b0 b1 b2 b3 b4 b5 b6 b7 ↦
          bool_and
            (bool_eq a0 b0)
            (bool_and
              (bool_eq a1 b1)
              (bool_and
                (bool_eq a2 b2)
                (bool_and
                  (bool_eq a3 b3)
                  (bool_and
                    (bool_eq a4 b4)
                    (bool_and (bool_eq a5 b5) (bool_and (bool_eq a6 b6) (bool_eq a7 b7)))))))
      }
  }

fn is_digit (o : Octet) : Bool =
  match o {
    MkOctet b0 b1 b2 b3 b4 b5 b6 b7 ↦
      bool_and
        (bool_not b7)
        (bool_and
          (bool_not b6)
          (bool_and
            b5
            (bool_and b4 (bool_or (bool_not b3) (bool_and (bool_not b2) (bool_not b1))))))
  }

fn is_white (o : Octet) : Bool =
  bool_or (byte_eq o blank) (bool_or (byte_eq o tab) (bool_or (byte_eq o lf) (byte_eq o cr)))

fn one (o : Octet) : List Octet = Cons Octet o (Nil Octet)

fn reverse_onto (a : Type) (xs : List a) (acc : List a) : List a =
  match xs {
    Nil ↦ acc;
    Cons x rest ↦ reverse_onto a rest (Cons a x acc)
  }

data NumberByte : Type where {
  ZeroDigit : NumberByte;
  OtherDigit : NumberByte;
  SignByte : NumberByte;
  PlusByte : NumberByte;
  FractionByte : NumberByte;
  ExponentByte : NumberByte;
  OtherByte : NumberByte
}

fn number_byte (o : Octet) : NumberByte =
  match is_digit o {
    True ↦
      match byte_eq o zero {
        True ↦ ZeroDigit;
        False ↦ OtherDigit
      };
    False ↦
      match byte_eq o minus {
        True ↦ SignByte;
        False ↦
          match byte_eq o plus {
            True ↦ PlusByte;
            False ↦
              match byte_eq o dot {
                True ↦ FractionByte;
                False ↦
                  match bool_or (byte_eq o lower_e) (byte_eq o upper_e) {
                    True ↦ ExponentByte;
                    False ↦ OtherByte
                  }
              }
          }
      }
  }

-- A number is read by one phase table. The phase after a spelling's last
-- octet decides whether EOF accepts it. `Finish` means the octet is not part
-- of a complete number and starts what follows it; `Reject` is a numeric
-- syntax error at that octet.
data NumberPhase : Type where {
  AfterSign : NumberPhase;
  LeadZero : NumberPhase;
  IntDigits : NumberPhase;
  FracStart : NumberPhase;
  FracDigits : NumberPhase;
  ExpStart : NumberPhase;
  ExpSign : NumberPhase;
  ExpDigits : NumberPhase
}

data NumberMove : Type where {
  Continue : NumberPhase → NumberMove;
  Finish : NumberMove;
  Reject : NumberMove
}

fn phase_accepting (p : NumberPhase) : Bool =
  match p {
    AfterSign ↦ False;
    LeadZero ↦ True;
    IntDigits ↦ True;
    FracStart ↦ False;
    FracDigits ↦ True;
    ExpStart ↦ False;
    ExpSign ↦ False;
    ExpDigits ↦ True
  }

-- After a complete prefix, a digit, `.`, `e` or `E` continues the number or
-- is an error. Every other octet finishes it.
fn complete_step
      (b : NumberByte)
      (zero_digit : NumberMove)
      (other_digit : NumberMove)
      (fraction : NumberMove)
      (exponent : NumberMove)
    : NumberMove =
  match b {
    ZeroDigit ↦ zero_digit;
    OtherDigit ↦ other_digit;
    FractionByte ↦ fraction;
    ExponentByte ↦ exponent;
    SignByte ↦ Finish;
    PlusByte ↦ Finish;
    OtherByte ↦ Finish
  }

-- Where a digit is still required, only a digit (or, after an exponent
-- marker, a sign) continues; every other octet is an error.
fn pending_step (b : NumberByte) (digit : NumberMove) (sign : NumberMove) : NumberMove =
  match b {
    ZeroDigit ↦ digit;
    OtherDigit ↦ digit;
    SignByte ↦ sign;
    PlusByte ↦ sign;
    FractionByte ↦ Reject;
    ExponentByte ↦ Reject;
    OtherByte ↦ Reject
  }

fn phase_step (p : NumberPhase) (b : NumberByte) : NumberMove =
  match p {
    AfterSign ↦
      match b {
        ZeroDigit ↦ Continue LeadZero;
        OtherDigit ↦ Continue IntDigits;
        SignByte ↦ Reject;
        PlusByte ↦ Reject;
        FractionByte ↦ Reject;
        ExponentByte ↦ Reject;
        OtherByte ↦ Reject
      };
    LeadZero ↦ complete_step b Reject Reject (Continue FracStart) (Continue ExpStart);
    IntDigits ↦
      complete_step
        b
        (Continue IntDigits)
        (Continue IntDigits)
        (Continue FracStart)
        (Continue ExpStart);
    FracStart ↦ pending_step b (Continue FracDigits) Reject;
    FracDigits ↦
      complete_step b (Continue FracDigits) (Continue FracDigits) Reject (Continue ExpStart);
    ExpStart ↦ pending_step b (Continue ExpDigits) (Continue ExpSign);
    ExpSign ↦ pending_step b (Continue ExpDigits) Reject;
    ExpDigits ↦ complete_step b (Continue ExpDigits) (Continue ExpDigits) Reject Reject
  }

fn start_phase (b : NumberByte) : NumberMove =
  match b {
    SignByte ↦ Continue AfterSign;
    ZeroDigit ↦ Continue LeadZero;
    OtherDigit ↦ Continue IntDigits;
    PlusByte ↦ Reject;
    FractionByte ↦ Reject;
    ExponentByte ↦ Reject;
    OtherByte ↦ Reject
  }

fn move_ok (m : NumberMove) (k : NumberPhase → Bool) : Bool =
  match m {
    Continue q ↦ k q;
    Finish ↦ False;
    Reject ↦ False
  }

-- The grammar check runs the same table over a whole spelling. It accepts
-- exactly when every octet continues and the final phase is accepting.
fn number_from (ds : List Octet) : NumberPhase → Bool =
  match ds {
    Nil ↦ phase_accepting;
    Cons o rest ↦ λp. move_ok (phase_step p (number_byte o)) (number_from rest)
  }

fn number_spelling (ds : List Octet) : Bool =
  match ds {
    Nil ↦ False;
    Cons o rest ↦ move_ok (start_phase (number_byte o)) (number_from rest)
  }

fn number_boundary (b : NumberByte) : Bool =
  match b {
    ZeroDigit ↦ False;
    OtherDigit ↦ False;
    SignByte ↦ True;
    PlusByte ↦ True;
    FractionByte ↦ False;
    ExponentByte ↦ False;
    OtherByte ↦ True
  }

fn number_suffix (rest : List Octet) : Bool =
  match rest {
    Nil ↦ True;
    Cons o tail ↦ number_boundary (number_byte o)
  }

fn is_marker (o : Octet) : Bool =
  bool_or (byte_eq o dot) (bool_or (byte_eq o lower_e) (byte_eq o upper_e))

fn mark_unless (marked : Bool) (spelling : List Octet) : List Octet =
  match marked {
    True ↦ spelling;
    False ↦ list_append Octet spelling (Cons Octet dot (one zero))
  }

-- Four bits, least significant first as in MkOctet. Fixed-width fields avoid
-- large Nat intermediates when decoding Unicode escapes.
data Nibble : Type where {
  Nib : Bool → Bool → Bool → Bool → Nibble
}

const n0 : Nibble = Nib False False False False

const na : Nibble = Nib False True False True

const nb : Nibble = Nib True True False True

const nc : Nibble = Nib False False True True

const nd : Nibble = Nib True False True True

const ne : Nibble = Nib False True True True

const nf : Nibble = Nib True True True True

fn ascii_hex_letter (lo : Nibble) : Option Nibble =
  match lo {
    Nib True False False False ↦ Some Nibble na;
    Nib False True False False ↦ Some Nibble nb;
    Nib True True False False ↦ Some Nibble nc;
    Nib False False True False ↦ Some Nibble nd;
    Nib True False True False ↦ Some Nibble ne;
    Nib False True True False ↦ Some Nibble nf;
    Nib a b c d ↦ None Nibble
  }

fn hex_digit (o : Octet) : Option Nibble =
  match o {
    MkOctet a b c d True True False False ↦
      match bool_or (bool_not d) (bool_and (bool_not c) (bool_not b)) {
        True ↦ Some Nibble (Nib a b c d);
        False ↦ None Nibble
      };
    MkOctet a b c d False e True False ↦ ascii_hex_letter (Nib a b c d);
    MkOctet a b c d e f g h ↦ None Nibble
  }

fn hex_ascii (n : Nibble) : Octet =
  match n {
    Nib False True False True ↦ lower_a;
    Nib True True False True ↦ lower_b;
    Nib False False True True ↦ MkOctet True True False False False True True False;
    Nib True False True True ↦ MkOctet False False True False False True True False;
    Nib False True True True ↦ lower_e;
    Nib True True True True ↦ lower_f;
    Nib a b c d ↦ MkOctet a b c d True True False False
  }

fn continuation (a : Bool) (b : Bool) (c : Bool) (d : Bool) (e : Bool) (f : Bool) : Octet =
  MkOctet a b c d e f False True

fn utf8_bmp (a : Nibble) (b : Nibble) (c : Nibble) (d : Nibble) : List Octet =
  match a {
    Nib a0 a1 a2 a3 ↦
      match b {
        Nib b0 b1 b2 b3 ↦
          match c {
            Nib c0 c1 c2 c3 ↦
              match d {
                Nib d0 d1 d2 d3 ↦
                  match bool_or a0 (bool_or a1 (bool_or a2 (bool_or a3 b3))) {
                    True ↦
                      Cons
                        Octet
                        (MkOctet a0 a1 a2 a3 False True True True)
                        (Cons
                          Octet
                          (continuation c2 c3 b0 b1 b2 b3)
                          (one (continuation d0 d1 d2 d3 c0 c1)));
                    False ↦
                      match bool_or b0 (bool_or b1 (bool_or b2 c3)) {
                        True ↦
                          Cons
                            Octet
                            (MkOctet c2 c3 b0 b1 b2 False True True)
                            (one (continuation d0 d1 d2 d3 c0 c1));
                        False ↦ one (MkOctet d0 d1 d2 d3 c0 c1 c2 False)
                      }
                  }
              }
          }
      }
  }

fn utf8_pair_bits
      (upper : Nibble)
      (h3 : Nibble)
      (l2 : Nibble)
      (l3 : Nibble)
      (l8 : Bool)
      (l9 : Bool)
      (u0 : Bool)
      (u1 : Bool)
      (u2 : Bool)
      (u3 : Bool)
      (carry : Bool)
    : List Octet =
  match upper {
    Nib h20 h21 h22 h23 ↦
      match h3 {
        Nib h30 h31 h32 h33 ↦
          match l2 {
            Nib l20 l21 l22 l23 ↦
              match l3 {
                Nib l30 l31 l32 l33 ↦
                  Cons
                    Octet
                    (MkOctet u2 u3 carry False True True True True)
                    (Cons
                      Octet
                      (continuation h32 h33 h20 h21 u0 u1)
                      (Cons
                        Octet
                        (continuation l22 l23 l8 l9 h30 h31)
                        (one (continuation l30 l31 l32 l33 l20 l21))))
              }
          }
      }
  }

fn utf8_pair
      (hi_b : Nibble)
      (hi_c : Nibble)
      (hi_d : Nibble)
      (lo_b : Nibble)
      (lo_c : Nibble)
      (lo_d : Nibble)
    : List Octet =
  match hi_b {
    Nib h8 h9 h10 h11 ↦
      match hi_c {
        Nib h4 h5 h6 h7 ↦
          match lo_b {
            Nib l8 l9 l10 l11 ↦
              let
                c1 = h6;
                c2 = bool_and c1 h7;
                c3 = bool_and c2 h8;
                c4 = bool_and c3 h9
              in
                utf8_pair_bits
                  hi_c
                  hi_d
                  lo_c
                  lo_d
                  l8
                  l9
                  (bool_not h6)
                  (bool_not (bool_eq h7 c1))
                  (bool_not (bool_eq h8 c2))
                  (bool_not (bool_eq h9 c3))
                  c4
          }
      }
  }

fn surrogate_kind (a : Nibble) (b : Nibble) : Option Bool =
  match a {
    Nib True False True True ↦
      match b {
        Nib p q high True ↦ Some Bool high;
        Nib a b c d ↦ None Bool
      };
    Nib a b c d ↦ None Bool
  }

fn short_escape (o : Octet) : Option Octet =
  match o {
    MkOctet False True False False False True False False ↦ Some Octet quote;
    MkOctet False False True True True False True False ↦ Some Octet backslash;
    MkOctet True True True True False True False False ↦ Some Octet slash;
    MkOctet False True False False False True True False ↦ Some Octet bs;
    MkOctet False True True False False True True False ↦ Some Octet ff;
    MkOctet False True True True False True True False ↦ Some Octet lf;
    MkOctet False True False False True True True False ↦ Some Octet cr;
    MkOctet False False True False True True True False ↦ Some Octet tab;
    MkOctet a b c d e f g h ↦ None Octet
  }

-- Partition the octet plane into raw text, JSON quote syntax and the two
-- writer escape forms. The reader rejects either control class when raw.
data QuoteByte : Type where {
  EndQuote : QuoteByte;
  StartEscape : QuoteByte;
  ShortQuote : Octet → QuoteByte;
  HexQuote : Bool → Nibble → QuoteByte;
  PlainQuote : QuoteByte
}

fn quote_byte (o : Octet) : QuoteByte =
  match o {
    MkOctet a b c d e f g h ↦
      match h {
        False ↦
          match d {
            False ↦
              match g {
                False ↦
                  match f {
                    False ↦ HexQuote e (Nib a b c False);
                    True ↦
                      match a {
                        False ↦
                          match b {
                            False ↦ PlainQuote;
                            True ↦
                              match c {
                                False ↦
                                  match e {
                                    False ↦ EndQuote;
                                    True ↦ PlainQuote
                                  };
                                True ↦ PlainQuote
                              }
                          };
                        True ↦ PlainQuote
                      }
                  };
                True ↦ PlainQuote
              };
            True ↦
              match f {
                False ↦
                  match e {
                    False ↦
                      match g {
                        False ↦
                          match a {
                            False ↦
                              match b {
                                False ↦
                                  match c {
                                    False ↦ ShortQuote lower_b;
                                    True ↦ ShortQuote lower_f
                                  };
                                True ↦
                                  match c {
                                    False ↦ ShortQuote lower_n;
                                    True ↦ HexQuote False (Nib False True True True)
                                  }
                              };
                            True ↦
                              match b {
                                False ↦
                                  match c {
                                    False ↦ ShortQuote lower_t;
                                    True ↦ ShortQuote lower_r
                                  };
                                True ↦ HexQuote False (Nib True True c True)
                              }
                          };
                        True ↦ PlainQuote
                      };
                    True ↦
                      match g {
                        False ↦ HexQuote True (Nib a b c True);
                        True ↦
                          match a {
                            False ↦
                              match b {
                                False ↦
                                  match c {
                                    False ↦ PlainQuote;
                                    True ↦ StartEscape
                                  };
                                True ↦ PlainQuote
                              };
                            True ↦ PlainQuote
                          }
                      }
                  };
                True ↦ PlainQuote
              }
          };
        True ↦ PlainQuote
      }
  }

fn ascii_zero_or_one (b : Bool) : Octet = MkOctet b False False False True True False False

fn escape_pair (code : Octet) : List Octet = Cons Octet backslash (one code)

fn escape_hex (hi : Bool) (lo : Nibble) : List Octet =
  Cons
    Octet
    backslash
    (Cons
      Octet
      lower_u
      (Cons
        Octet
        zero
        (Cons Octet zero (Cons Octet (ascii_zero_or_one hi) (one (hex_ascii lo))))))

fn escape_octet (o : Octet) : List Octet =
  match quote_byte o {
    EndQuote ↦ escape_pair quote;
    StartEscape ↦ escape_pair backslash;
    ShortQuote code ↦ escape_pair code;
    HexQuote hi lo ↦ escape_hex hi lo;
    PlainQuote ↦ one o
  }

fn quoted_tail (xs : List Octet) : List Octet =
  match xs {
    Nil ↦ one quote;
    Cons h t ↦ list_append Octet (escape_octet h) (quoted_tail t)
  }

fn quoted (xs : List Octet) : List Octet = Cons Octet quote (quoted_tail xs)

fn array_sep (xs : List JsonText) (wire : List Octet) : List Octet =
  match xs {
    Nil ↦ wire;
    Cons h t ↦ Cons Octet comma wire
  }

fn object_sep (ms : List (Pair (List Octet) JsonText)) (wire : List Octet) : List Octet =
  match ms {
    Nil ↦ wire;
    Cons m t ↦ Cons Octet comma wire
  }

const null_tail : List Octet = Cons Octet lower_u (Cons Octet lower_l (one lower_l))

const true_tail : List Octet = Cons Octet lower_r (Cons Octet lower_u (one lower_e))

const false_tail : List Octet =
  Cons Octet lower_a (Cons Octet lower_l (Cons Octet lower_s (one lower_e)))

fn member (key : List Octet) (v : JsonText) : Pair (List Octet) JsonText =
  mk_pair (List Octet) JsonText key v

-- Slot describes where a completed value goes. Non-root slots hold the
-- enclosing container's accumulated children and its own return slot.
-- Scanner accumulators hold the newest piece first. A completed key is
-- already in wire order when it is stored in ObjectSlot or ObjectColon.
data Slot : Type where {
  RootSlot : Slot;
  ArraySlot : List JsonText → Slot → Slot;
  ObjectSlot : List Octet → List (Pair (List Octet) JsonText) → Slot → Slot
}

data Gap : Type where {
  ValueGap : Slot → Gap;
  ArrayStart : Slot → Gap;
  ArrayAfter : List JsonText → Slot → Gap;
  ObjectStart : Slot → Gap;
  ObjectKey : List (Pair (List Octet) JsonText) → Slot → Gap;
  ObjectColon : List Octet → List (Pair (List Octet) JsonText) → Slot → Gap;
  ObjectAfter : List (Pair (List Octet) JsonText) → Slot → Gap
}

data QuoteSlot : Type where {
  StringSlot : Slot → QuoteSlot;
  KeySlot : List (Pair (List Octet) JsonText) → Slot → QuoteSlot
}

data HighUnit : Type where {
  NoHigh : HighUnit;
  High : Nibble → Nibble → Nibble → HighUnit
}

data QuotedMode : Type where {
  QuotedRaw : QuotedMode;
  QuotedEscape : QuotedMode;
  Hex0 : HighUnit → QuotedMode;
  Hex1 : HighUnit → Nibble → QuotedMode;
  Hex2 : HighUnit → Nibble → Nibble → QuotedMode;
  Hex3 : HighUnit → Nibble → Nibble → Nibble → QuotedMode;
  LowSlash : HighUnit → QuotedMode;
  LowU : HighUnit → QuotedMode
}

data State : Type where {
  InGap : Gap → State;
  InLiteral : List Octet → JsonText → Slot → State;
  InQuotes : QuotedMode → List Octet → QuoteSlot → State;
  InNumber : NumberPhase → List Octet → Slot → State
}

data Advance : Type where {
  More : State → Advance;
  TakeHere : JsonText → Advance;
  TakeBefore : JsonText → Advance;
  Refuse : TextError → Advance
}

fn gap (g : Gap) : Advance = More (InGap g)

fn next_value (slot : Slot) : Advance = gap (ValueGap slot)

fn bad (o : Octet) : Advance = Refuse (TextUnexpected o)

fn accept (v : JsonText) (slot : Slot) : Advance =
  match slot {
    RootSlot ↦ TakeHere v;
    ArraySlot xs parent ↦ gap (ArrayAfter (Cons JsonText v xs) parent);
    ObjectSlot key ms parent ↦
      gap (ObjectAfter (Cons (Pair (List Octet) JsonText) (member key v) ms) parent)
  }

fn in_quotes (mode : QuotedMode) (xs : List Octet) (slot : QuoteSlot) : Advance =
  More (InQuotes mode xs slot)

fn raw_quotes (xs : List Octet) (slot : QuoteSlot) : Advance = in_quotes QuotedRaw xs slot

fn end_quotes (xs : List Octet) (slot : QuoteSlot) : Advance =
  match slot {
    StringSlot parent ↦ accept (TextString (reverse_onto Octet xs (Nil Octet))) parent;
    KeySlot ms parent ↦ gap (ObjectColon (reverse_onto Octet xs (Nil Octet)) ms parent)
  }

fn scalar_end
      (o : Octet)
      (high : HighUnit)
      (a : Nibble)
      (b : Nibble)
      (c : Nibble)
      (d : Nibble)
      (xs : List Octet)
      (slot : QuoteSlot)
    : Advance =
  match high {
    NoHigh ↦
      match surrogate_kind a b {
        None ↦ raw_quotes (reverse_onto Octet (utf8_bmp a b c d) xs) slot;
        Some is_low ↦
          match is_low {
            True ↦ bad o;
            False ↦ in_quotes (LowSlash (High b c d)) xs slot
          }
      };
    High hb hc hd ↦
      match surrogate_kind a b {
        None ↦ bad o;
        Some is_low ↦
          match is_low {
            True ↦ raw_quotes (reverse_onto Octet (utf8_pair hb hc hd b c d) xs) slot;
            False ↦ bad o
          }
      }
  }

fn on_hex (o : Octet) (k : Nibble → Advance) : Advance =
  match hex_digit o {
    None ↦ bad o;
    Some n ↦ k n
  }

fn expect_byte (o : Octet) (expected : Octet) (yes : Advance) : Advance =
  match byte_eq o expected {
    True ↦ yes;
    False ↦ bad o
  }

fn quoted_step (o : Octet) (mode : QuotedMode) (xs : List Octet) (slot : QuoteSlot) : Advance =
  match mode {
    QuotedRaw ↦
      match quote_byte o {
        EndQuote ↦ end_quotes xs slot;
        StartEscape ↦ in_quotes QuotedEscape xs slot;
        PlainQuote ↦ raw_quotes (Cons Octet o xs) slot;
        ShortQuote code ↦ bad o;
        HexQuote hi lo ↦ bad o
      };
    QuotedEscape ↦
      match short_escape o {
        Some byte ↦ raw_quotes (Cons Octet byte xs) slot;
        None ↦ expect_byte o lower_u (in_quotes (Hex0 NoHigh) xs slot)
      };
    Hex0 hi ↦ on_hex o (λa. in_quotes (Hex1 hi a) xs slot);
    Hex1 hi a ↦ on_hex o (λb. in_quotes (Hex2 hi a b) xs slot);
    Hex2 hi a b ↦ on_hex o (λc. in_quotes (Hex3 hi a b c) xs slot);
    Hex3 hi a b c ↦ on_hex o (λd. scalar_end o hi a b c d xs slot);
    LowSlash hi ↦ expect_byte o backslash (in_quotes (LowU hi) xs slot);
    LowU hi ↦ expect_byte o lower_u (in_quotes (Hex0 hi) xs slot)
  }

fn begin_other (o : Octet) (slot : Slot) : Advance =
  match byte_eq o quote {
    True ↦ raw_quotes (Nil Octet) (StringSlot slot);
    False ↦
      match byte_eq o lbracket {
        True ↦ gap (ArrayStart slot);
        False ↦
          match byte_eq o lbrace {
            True ↦ gap (ObjectStart slot);
            False ↦
              match byte_eq o lower_n {
                True ↦ More (InLiteral null_tail TextNull slot);
                False ↦
                  match byte_eq o lower_t {
                    True ↦ More (InLiteral true_tail (TextBool True) slot);
                    False ↦
                      expect_byte o lower_f (More (InLiteral false_tail (TextBool False) slot))
                  }
              }
          }
      }
  }

fn begin_structural (o : Octet) (slot : Slot) (first_array : Bool) : Advance =
  match first_array {
    True ↦
      match is_white o {
        True ↦ gap (ArrayStart slot);
        False ↦
          match byte_eq o rbracket {
            True ↦ accept (TextArray (Nil JsonText)) slot;
            False ↦ begin_other o (ArraySlot (Nil JsonText) slot)
          }
      };
    False ↦
      match is_white o {
        True ↦ next_value slot;
        False ↦ begin_other o slot
      }
  }

fn value_slot (slot : Slot) (first_array : Bool) : Slot =
  match first_array {
    True ↦ ArraySlot (Nil JsonText) slot;
    False ↦ slot
  }

fn begin_value (b : NumberByte) (o : Octet) (slot : Slot) (first_array : Bool) : Advance =
  match b {
    SignByte ↦ More (InNumber AfterSign (one o) (value_slot slot first_array));
    ZeroDigit ↦ More (InNumber LeadZero (one o) (value_slot slot first_array));
    OtherDigit ↦ More (InNumber IntDigits (one o) (value_slot slot first_array));
    OtherByte ↦ begin_structural o slot first_array;
    PlusByte ↦ begin_structural o slot first_array;
    FractionByte ↦ bad o;
    ExponentByte ↦ bad o
  }

fn begin_key (o : Octet) (ms : List (Pair (List Octet) JsonText)) (slot : Slot) : Advance =
  expect_byte o quote (raw_quotes (Nil Octet) (KeySlot ms slot))

fn structural_step (o : Octet) (g : Gap) : Advance =
  match g {
    ValueGap slot ↦ begin_value (number_byte o) o slot False;
    ArrayStart slot ↦ begin_value (number_byte o) o slot True;
    ArrayAfter xs slot ↦
      match byte_eq o comma {
        True ↦ next_value (ArraySlot xs slot);
        False ↦
          expect_byte
            o
            rbracket
            (accept (TextArray (reverse_onto JsonText xs (Nil JsonText))) slot)
      };
    ObjectStart slot ↦
      match byte_eq o rbrace {
        True ↦ accept (TextObject (Nil (Pair (List Octet) JsonText))) slot;
        False ↦ begin_key o (Nil (Pair (List Octet) JsonText)) slot
      };
    ObjectKey ms slot ↦ begin_key o ms slot;
    ObjectColon key ms slot ↦ expect_byte o colon (next_value (ObjectSlot key ms slot));
    ObjectAfter ms slot ↦
      match byte_eq o comma {
        True ↦ gap (ObjectKey ms slot);
        False ↦
          expect_byte
            o
            rbrace
            (accept
              (TextObject
                (reverse_onto
                  (Pair (List Octet) JsonText)
                  ms
                  (Nil (Pair (List Octet) JsonText))))
              slot)
      }
  }

fn gap_step (o : Octet) (g : Gap) : Advance =
  match g {
    ValueGap slot ↦ begin_value (number_byte o) o slot False;
    ArrayStart slot ↦ begin_value (number_byte o) o slot True;
    ArrayAfter xs slot ↦ gap_white o g;
    ObjectStart slot ↦ gap_white o g;
    ObjectKey ms slot ↦ gap_white o g;
    ObjectColon key ms slot ↦ gap_white o g;
    ObjectAfter ms slot ↦ gap_white o g
  }

fn gap_white (o : Octet) (g : Gap) : Advance =
  match is_white o {
    True ↦ gap g;
    False ↦ structural_step o g
  }

fn after_number (o : Octet) (ds : List Octet) (slot : Slot) : Advance =
  match slot {
    RootSlot ↦ TakeBefore (TextNumber (reverse_onto Octet ds (Nil Octet)));
    ArraySlot xs parent ↦
      gap_step
        o
        (ArrayAfter (Cons JsonText (TextNumber (reverse_onto Octet ds (Nil Octet))) xs) parent);
    ObjectSlot key ms parent ↦
      gap_step
        o
        (ObjectAfter
          (Cons
            (Pair (List Octet) JsonText)
            (member key (TextNumber (reverse_onto Octet ds (Nil Octet))))
            ms)
          parent)
  }

fn number_advance (m : NumberMove) (o : Octet) (ds : List Octet) (slot : Slot) : Advance =
  match m {
    Continue q ↦ More (InNumber q (Cons Octet o ds) slot);
    Finish ↦ after_number o ds slot;
    Reject ↦ bad o
  }

fn on_literal (o : Octet) (chars : List Octet) (v : JsonText) (slot : Slot) : Advance =
  match chars {
    Nil ↦ bad o;
    Cons h tail ↦
      expect_byte
        o
        h
        (match tail {
          Nil ↦ accept v slot;
          Cons x xs ↦ More (InLiteral tail v slot)
        })
  }

fn step (o : Octet) (s : State) : Advance =
  match s {
    InGap g ↦ gap_step o g;
    InLiteral chars v slot ↦ on_literal o chars v slot;
    InQuotes mode xs slot ↦ quoted_step o mode xs slot;
    InNumber p ds slot ↦ number_advance (phase_step p (number_byte o)) o ds slot
  }

data Scan : Type where {
  Awaiting : State → Scan;
  Scanned : JsonText → List Octet → Scan;
  ScanError : TextError → Scan
}

-- EOF policy is not part of step. Scanning a prefix can end in a state that
-- remains live on extension, even if EOF would accept it as a root number.
fn scan (input : List Octet) (state : State) : Scan =
  match input {
    Nil ↦ Awaiting state;
    Cons o tail ↦
      match step o state {
        More next ↦ scan tail next;
        TakeHere value ↦ Scanned value tail;
        TakeBefore value ↦ Scanned value (Cons Octet o tail);
        Refuse error ↦ ScanError error
      }
  }

fn resume (a : Advance) (o : Octet) (tail : List Octet) : Scan =
  match a {
    More next ↦ scan tail next;
    TakeHere value ↦ Scanned value tail;
    TakeBefore value ↦ Scanned value (Cons Octet o tail);
    Refuse error ↦ ScanError error
  }

fn after_value (a : Advance) (tail : List Octet) : Scan =
  match a {
    More next ↦ scan tail next;
    TakeHere value ↦ Scanned value tail;
    TakeBefore value ↦ Scanned value tail;
    Refuse error ↦ ScanError error
  }

fn ok_at
      (value : JsonText) (rest : List Octet)
    : Result TextError (Pair JsonText (List Octet)) =
  Ok TextError (Pair JsonText (List Octet)) (mk_pair JsonText (List Octet) value rest)

fn err_at (error : TextError) : Result TextError (Pair JsonText (List Octet)) =
  Err TextError (Pair JsonText (List Octet)) error

-- EOF completes only a root number whose phase is accepting. A number in a
-- composite still needs the composite's closing syntax.
fn number_at_end
      (p : NumberPhase) (ds : List Octet) (slot : Slot)
    : Result TextError (Pair JsonText (List Octet)) =
  match slot {
    RootSlot ↦
      match phase_accepting p {
        True ↦ ok_at (TextNumber (reverse_onto Octet ds (Nil Octet))) (Nil Octet);
        False ↦ err_at TextIncomplete
      };
    ArraySlot xs parent ↦ err_at TextIncomplete;
    ObjectSlot key ms parent ↦ err_at TextIncomplete
  }

fn at_end (s : State) : Result TextError (Pair JsonText (List Octet)) =
  match s {
    InNumber p ds slot ↦ number_at_end p ds slot;
    InGap g ↦ err_at TextIncomplete;
    InLiteral chars v slot ↦ err_at TextIncomplete;
    InQuotes mode xs slot ↦ err_at TextIncomplete
  }

fn observe (scan_result : Scan) : Result TextError (Pair JsonText (List Octet)) =
  match scan_result {
    Awaiting s ↦ at_end s;
    Scanned value rest ↦ ok_at value rest;
    ScanError error ↦ err_at error
  }

const initial : State = InGap (ValueGap RootSlot)

-- A checked transition replaces the scanner's first step without changing
-- how the rest is handled (including the unconsumed number boundary).
theorem scan_step
      (o : Octet) (tail : List Octet) (s : State) (a : Advance)
    : Equal Advance (step o s) a → Equal Scan (scan (Cons Octet o tail) s) (resume a o tail) =
  λtransition. cong Advance Scan (step o s) a (λz. resume z o tail) transition

const TextReadResult : Type = Result TextError (Pair JsonText (List Octet))

fn read_from (input : List Octet) (s : State) : TextReadResult = observe (scan input s)

fn returned (v : JsonText) (slot : Slot) (rest : List Octet) : TextReadResult =
  observe (after_value (accept v slot) rest)

theorem reverse_onto_twice
      (a : Type) (xs : List a) (r : List a) (tail : List a)
    : Equal
        (List a)
        (reverse_onto a (reverse_onto a xs r) tail)
        (reverse_onto a r (list_append a xs tail)) =
  match xs {
    Nil ↦ Refl;
    Cons h t ↦ reverse_onto_twice a t (Cons a h r) tail
  }

theorem reverse_onto_finished
      (a : Type) (xs : List a)
    : Equal (List a) (reverse_onto a (reverse_onto a xs (Nil a)) (Nil a)) xs =
  trans
    (List a)
    (reverse_onto a (reverse_onto a xs (Nil a)) (Nil a))
    (list_append a xs (Nil a))
    xs
    (reverse_onto_twice a xs (Nil a) (Nil a))
    ((proof right_unit for list_append) a xs)

fn variant_gap (slot : Slot) (first_array : Bool) : Gap =
  match first_array {
    True ↦ ArrayStart slot;
    False ↦ ValueGap slot
  }

theorem step_begin
      (o : Octet) (slot : Slot) (first_array : Bool)
    : Equal Advance
        (step o (InGap (variant_gap slot first_array)))
        (begin_value (number_byte o) o slot first_array) =
  match first_array {
    True ↦ Refl;
    False ↦ Refl
  }

theorem digit_resume
      (o : Octet) (tail : List Octet) (ds : List Octet) (slot : Slot)
    : Equal Scan
        (resume (after_number o ds slot) o tail)
        (after_value
          (accept (TextNumber (reverse_onto Octet ds (Nil Octet))) slot)
          (Cons Octet o tail)) =
  match slot {
    RootSlot ↦ Refl;
    ArraySlot xs parent ↦ Refl;
    ObjectSlot key ms parent ↦ Refl
  }

-- A boundary octet after an accepting phase finishes the number.
theorem complete_finish
      (b : NumberByte)
      (zero_digit : NumberMove)
      (other_digit : NumberMove)
      (fraction : NumberMove)
      (exponent : NumberMove)
    : IsTrue (number_boundary b)
      → Equal NumberMove (complete_step b zero_digit other_digit fraction exponent) Finish =
  match b {
    SignByte ↦ λok. Proved;
    PlusByte ↦ λok. Proved;
    OtherByte ↦ λok. Proved;
    ZeroDigit ↦ λok. absurd ok;
    OtherDigit ↦ λok. absurd ok;
    FractionByte ↦ λok. absurd ok;
    ExponentByte ↦ λok. absurd ok
  }

theorem finish_step
      (p : NumberPhase) (b : NumberByte)
    : IsTrue (phase_accepting p)
      → IsTrue (number_boundary b)
      → Equal NumberMove (phase_step p b) Finish =
  match p {
    LeadZero ↦ λa. complete_finish b Reject Reject (Continue FracStart) (Continue ExpStart);
    IntDigits ↦
      λa.
        complete_finish
          b
          (Continue IntDigits)
          (Continue IntDigits)
          (Continue FracStart)
          (Continue ExpStart);
    FracDigits ↦
      λa.
        complete_finish
          b
          (Continue FracDigits)
          (Continue FracDigits)
          Reject
          (Continue ExpStart);
    ExpDigits ↦ λa. complete_finish b (Continue ExpDigits) (Continue ExpDigits) Reject Reject;
    AfterSign ↦ λa. absurd a;
    FracStart ↦ λa. absurd a;
    ExpStart ↦ λa. absurd a;
    ExpSign ↦ λa. absurd a
  }

theorem number_eof
      (slot : Slot) (p : NumberPhase) (acc : List Octet)
    : IsTrue (phase_accepting p)
      → Equal TextReadResult
        (at_end (InNumber p acc slot))
        (returned (TextNumber (reverse_onto Octet acc (Nil Octet))) slot (Nil Octet)) =
  match slot {
    RootSlot ↦
      match p {
        LeadZero ↦ λa. Refl;
        IntDigits ↦ λa. Refl;
        FracDigits ↦ λa. Refl;
        ExpDigits ↦ λa. Refl;
        AfterSign ↦ λa. absurd a;
        FracStart ↦ λa. absurd a;
        ExpStart ↦ λa. absurd a;
        ExpSign ↦ λa. absurd a
      };
    ArraySlot xs parent ↦ λa. Proved;
    ObjectSlot key ms parent ↦ λa. Proved
  }

-- After the last octet of the spelling: EOF, or an admissible boundary octet.
theorem number_end
      (rest : List Octet) (acc : List Octet) (slot : Slot) (p : NumberPhase)
    : IsTrue (phase_accepting p)
      → IsTrue (number_suffix rest)
      → Equal TextReadResult
        (read_from rest (InNumber p acc slot))
        (returned (TextNumber (reverse_onto Octet acc (Nil Octet))) slot rest) =
  match rest {
    Nil ↦ λa suffix. number_eof slot p acc a;
    Cons o tail ↦
      λa suffix.
        trans
          TextReadResult
          (observe (resume (number_advance (phase_step p (number_byte o)) o acc slot) o tail))
          (observe (resume (after_number o acc slot) o tail))
          (returned (TextNumber (reverse_onto Octet acc (Nil Octet))) slot (Cons Octet o tail))
          (cong
            NumberMove
            TextReadResult
            (phase_step p (number_byte o))
            Finish
            (λm. observe (resume (number_advance m o acc slot) o tail))
            (finish_step p (number_byte o) a suffix))
          (cong
            Scan
            TextReadResult
            (resume (after_number o acc slot) o tail)
            (after_value
              (accept (TextNumber (reverse_onto Octet acc (Nil Octet))) slot)
              (Cons Octet o tail))
            observe
            (digit_resume o tail acc slot))
  }

theorem number_move
      (m : NumberMove)
      (o : Octet)
      (tail : List Octet)
      (rest : List Octet)
      (acc : List Octet)
      (slot : Slot)
    : ((q : NumberPhase)
        → (next : List Octet)
        → IsTrue
        (number_from tail q)
        → Equal
        TextReadResult
        (read_from (list_append Octet tail rest) (InNumber q next slot))
        (returned
          (TextNumber (reverse_onto Octet (reverse_onto Octet tail next) (Nil Octet)))
          slot
          rest))
      → IsTrue (move_ok m (number_from tail))
      → Equal TextReadResult
        (observe (resume (number_advance m o acc slot) o (list_append Octet tail rest)))
        (returned
          (TextNumber
            (reverse_onto Octet (reverse_onto Octet tail (Cons Octet o acc)) (Nil Octet)))
          slot
          rest) =
  match m {
    Continue q ↦ λih ok. ih q (Cons Octet o acc) ok;
    Finish ↦ λih ok. absurd ok;
    Reject ↦ λih ok. absurd ok
  }

-- The number induction: scanning a spelling accepted from phase `p` reads
-- through its last octet and then returns the whole leaf at its slot.
theorem read_number
      (xs : List Octet)
    : (rest : List Octet)
      → (acc : List Octet)
      → (slot : Slot)
      → (p : NumberPhase)
      → IsTrue (number_from xs p)
      → IsTrue (number_suffix rest)
      → Equal TextReadResult
        (read_from (list_append Octet xs rest) (InNumber p acc slot))
        (returned
          (TextNumber (reverse_onto Octet (reverse_onto Octet xs acc) (Nil Octet)))
          slot
          rest) =
  match xs {
    Nil ↦ λrest acc slot p ok suffix. number_end rest acc slot p ok suffix;
    Cons o tail ↦
      λrest acc slot p ok suffix.
        number_move
          (phase_step p (number_byte o))
          o
          tail
          rest
          acc
          slot
          (λq next tail_ok. read_number tail rest next slot q tail_ok suffix)
          ok
  }

theorem read_number_start
      (b : NumberByte)
      (o : Octet)
      (tail : List Octet)
      (rest : List Octet)
      (slot : Slot)
      (first_array : Bool)
    : IsTrue (move_ok (start_phase b) (number_from tail))
      → IsTrue (number_suffix rest)
      → Equal TextReadResult
        (observe (resume (begin_value b o slot first_array) o (list_append Octet tail rest)))
        (returned
          (TextNumber (reverse_onto Octet (reverse_onto Octet tail (one o)) (Nil Octet)))
          (value_slot slot first_array)
          rest) =
  match b {
    SignByte ↦ read_number tail rest (one o) (value_slot slot first_array) AfterSign;
    ZeroDigit ↦ read_number tail rest (one o) (value_slot slot first_array) LeadZero;
    OtherDigit ↦ read_number tail rest (one o) (value_slot slot first_array) IntDigits;
    PlusByte ↦ λok. absurd ok;
    FractionByte ↦ λok. absurd ok;
    ExponentByte ↦ λok. absurd ok;
    OtherByte ↦ λok. absurd ok
  }

theorem number_round_trip
      (digits : List Octet) (rest : List Octet) (slot : Slot) (first_array : Bool)
    : IsTrue (number_spelling digits)
      → IsTrue (number_suffix rest)
      → Equal TextReadResult
        (read_from (list_append Octet digits rest) (InGap (variant_gap slot first_array)))
        (returned (TextNumber digits) (value_slot slot first_array) rest) =
  match digits {
    Nil ↦ λvalid. absurd valid;
    Cons o tail ↦
      λvalid suffix.
        let
          input = list_append Octet tail rest;
          dest = value_slot slot first_array;
          spelled = reverse_onto Octet (reverse_onto Octet tail (one o)) (Nil Octet)
        in
          trans
            TextReadResult
            (observe (resume (step o (InGap (variant_gap slot first_array))) o input))
            (observe (resume (begin_value (number_byte o) o slot first_array) o input))
            (returned (TextNumber (Cons Octet o tail)) dest rest)
            (cong
              Advance
              TextReadResult
              (step o (InGap (variant_gap slot first_array)))
              (begin_value (number_byte o) o slot first_array)
              (λa. observe (resume a o input))
              (step_begin o slot first_array))
            (trans
              TextReadResult
              (observe (resume (begin_value (number_byte o) o slot first_array) o input))
              (returned (TextNumber spelled) dest rest)
              (returned (TextNumber (Cons Octet o tail)) dest rest)
              (read_number_start (number_byte o) o tail rest slot first_array valid suffix)
              (cong
                (List Octet)
                TextReadResult
                spelled
                (Cons Octet o tail)
                (λxs. returned (TextNumber xs) dest rest)
                (reverse_onto_finished Octet (Cons Octet o tail))))
  }

-- Every spelling the marker test admits still has a marker after `.0` is
-- appended where none was present.
theorem or_true (b : Bool) : Equal Bool (bool_or b True) True =
  match b {
    True ↦ Proved;
    False ↦ Proved
  }

theorem marker_after
      (xs : List Octet) (tail : List Octet)
    : Equal Bool (number_has_marker (list_append Octet xs (Cons Octet dot tail))) True =
  match xs {
    Nil ↦ Proved;
    Cons o rest ↦
      trans
        Bool
        (bool_or
          (is_marker o)
          (number_has_marker (list_append Octet rest (Cons Octet dot tail))))
        (bool_or (is_marker o) True)
        True
        (cong
          Bool
          Bool
          (number_has_marker (list_append Octet rest (Cons Octet dot tail)))
          True
          (λz. bool_or (is_marker o) z)
          (marker_after rest tail))
        (or_true (is_marker o))
  }

theorem mark_unless_marked
      (marked : Bool) (spelling : List Octet)
    : Equal Bool (number_has_marker spelling) marked
      → Equal Bool (number_has_marker (mark_unless marked spelling)) True =
  match marked {
    True ↦ λhas. has;
    False ↦ λhas. marker_after spelling (one zero)
  }

theorem hex_ascii_decodes
      (lo : Nibble)
    : Equal (Option Nibble) (hex_digit (hex_ascii lo)) (Some Nibble lo) =
  match lo {
    Nib a b c d ↦
      match a {
        False ↦
          match b {
            False ↦
              match c {
                False ↦
                  match d {
                    False ↦ Refl;
                    True ↦ Refl
                  };
                True ↦
                  match d {
                    False ↦ Refl;
                    True ↦ Refl
                  }
              };
            True ↦
              match c {
                False ↦
                  match d {
                    False ↦ Refl;
                    True ↦ Refl
                  };
                True ↦
                  match d {
                    False ↦ Refl;
                    True ↦ Refl
                  }
              }
          };
        True ↦
          match b {
            False ↦
              match c {
                False ↦
                  match d {
                    False ↦ Refl;
                    True ↦ Refl
                  };
                True ↦
                  match d {
                    False ↦ Refl;
                    True ↦ Refl
                  }
              };
            True ↦
              match c {
                False ↦
                  match d {
                    False ↦ Refl;
                    True ↦ Refl
                  };
                True ↦
                  match d {
                    False ↦ Refl;
                    True ↦ Refl
                  }
              }
          }
      }
  }

fn control_byte (hi : Bool) (lo : Nibble) : Octet =
  match lo {
    Nib a b c d ↦ MkOctet a b c d hi False False False
  }

theorem scan_c0_scalar
      (hi : Bool) (lo : Nibble) (xs : List Octet) (slot : QuoteSlot)
    : Equal Advance
        (scalar_end (hex_ascii lo) NoHigh n0 n0 (Nib hi False False False) lo xs slot)
        (raw_quotes (Cons Octet (control_byte hi lo) xs) slot) =
  match lo {
    Nib a b c d ↦ Refl
  }

theorem scan_hex_piece
      (hi : Bool) (lo : Nibble) (rest : List Octet) (acc : List Octet) (slot : QuoteSlot)
    : Equal Scan
        (scan (list_append Octet (escape_hex hi lo) rest) (InQuotes QuotedRaw acc slot))
        (scan rest (InQuotes QuotedRaw (Cons Octet (control_byte hi lo) acc) slot)) =
  let
    o = hex_ascii lo;
    c = Nib hi False False False;
    endpoint = raw_quotes (Cons Octet (control_byte hi lo) acc) slot
  in
    trans
      Scan
      (resume (on_hex o (λd. scalar_end o NoHigh n0 n0 c d acc slot)) o rest)
      (resume (scalar_end o NoHigh n0 n0 c lo acc slot) o rest)
      (resume endpoint o rest)
      (cong
        (Option Nibble)
        Scan
        (hex_digit o)
        (Some Nibble lo)
        (λm. resume (hex_cont m o c acc slot) o rest)
        (hex_ascii_decodes lo))
      (cong
        Advance
        Scan
        (scalar_end o NoHigh n0 n0 c lo acc slot)
        endpoint
        (λa. resume a o rest)
        (scan_c0_scalar hi lo acc slot))

fn hex_cont
      (m : Option Nibble) (o : Octet) (c : Nibble) (acc : List Octet) (slot : QuoteSlot)
    : Advance =
  match m {
    None ↦ bad o;
    Some d ↦ scalar_end o NoHigh n0 n0 c d acc slot
  }

theorem scan_quote_piece
      (o : Octet) (rest : List Octet) (acc : List Octet) (slot : QuoteSlot)
    : Equal Scan
        (scan (list_append Octet (escape_octet o) rest) (InQuotes QuotedRaw acc slot))
        (scan rest (InQuotes QuotedRaw (Cons Octet o acc) slot)) =
  match o {
    MkOctet a b c d e f g h ↦
      match h {
        False ↦
          match d {
            False ↦
              match g {
                False ↦
                  match f {
                    False ↦ scan_hex_piece e (Nib a b c False) rest acc slot;
                    True ↦
                      match a {
                        False ↦
                          match b {
                            False ↦ Refl;
                            True ↦
                              match c {
                                False ↦
                                  match e {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  };
                                True ↦ Refl
                              }
                          };
                        True ↦ Refl
                      }
                  };
                True ↦ Refl
              };
            True ↦
              match f {
                False ↦
                  match e {
                    False ↦
                      match g {
                        False ↦
                          match a {
                            False ↦
                              match b {
                                False ↦
                                  match c {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  };
                                True ↦
                                  match c {
                                    False ↦ Refl;
                                    True ↦
                                      scan_hex_piece
                                        False
                                        (Nib False True True True)
                                        rest
                                        acc
                                        slot
                                  }
                              };
                            True ↦
                              match b {
                                False ↦
                                  match c {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  };
                                True ↦ scan_hex_piece False (Nib True True c True) rest acc slot
                              }
                          };
                        True ↦ Refl
                      };
                    True ↦
                      match g {
                        False ↦ scan_hex_piece True (Nib a b c True) rest acc slot;
                        True ↦
                          match a {
                            False ↦
                              match b {
                                False ↦
                                  match c {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  };
                                True ↦ Refl
                              };
                            True ↦ Refl
                          }
                      }
                  };
                True ↦ Refl
              }
          };
        True ↦ Refl
      }
  }

theorem resume_accept
      (v : JsonText) (slot : Slot) (o : Octet) (rest : List Octet)
    : Equal Scan (resume (accept v slot) o rest) (after_value (accept v slot) rest) =
  match slot {
    RootSlot ↦ Refl;
    ArraySlot xs parent ↦ Refl;
    ObjectSlot k ms parent ↦ Refl
  }

theorem resume_quotes_end
      (s : List Octet) (slot : QuoteSlot) (rest : List Octet)
    : Equal Scan
        (resume (end_quotes s slot) quote rest)
        (after_value (end_quotes s slot) rest) =
  match slot {
    StringSlot parent ↦
      resume_accept (TextString (reverse_onto Octet s (Nil Octet))) parent quote rest;
    KeySlot ms parent ↦ Refl
  }

theorem scan_quoted_tail
      (xs : List Octet) (rest : List Octet) (acc : List Octet) (slot : QuoteSlot)
    : Equal Scan
        (scan (list_append Octet (quoted_tail xs) rest) (InQuotes QuotedRaw acc slot))
        (after_value (end_quotes (reverse_onto Octet xs acc) slot) rest) =
  match xs {
    Nil ↦ resume_quotes_end acc slot rest;
    Cons o tail ↦
      let
        frag = escape_octet o;
        more = quoted_tail tail;
        input = list_append Octet more rest;
        next = Cons Octet o acc;
        start = InQuotes QuotedRaw acc slot;
        finish = after_value (end_quotes (reverse_onto Octet tail next) slot) rest
      in
        trans
          Scan
          (scan (list_append Octet (list_append Octet frag more) rest) start)
          (scan (list_append Octet frag input) start)
          finish
          (cong
            (List Octet)
            Scan
            (list_append Octet (list_append Octet frag more) rest)
            (list_append Octet frag input)
            (λwire. scan wire start)
            ((proof assoc for list_append) Octet frag more rest))
          (trans
            Scan
            (scan (list_append Octet frag input) start)
            (scan input (InQuotes QuotedRaw next slot))
            finish
            (scan_quote_piece o input acc slot)
            (scan_quoted_tail tail rest next slot))
  }

theorem scan_closed_string
      (xs : List Octet) (rest : List Octet) (slot : Slot)
    : Equal Scan
        (scan
          (list_append Octet (quoted_tail xs) rest)
          (InQuotes QuotedRaw (Nil Octet) (StringSlot slot)))
        (after_value (accept (TextString xs) slot) rest) =
  let
    finished = reverse_onto Octet (reverse_onto Octet xs (Nil Octet)) (Nil Octet);
    finish : List Octet → Scan = λzs. after_value (accept (TextString zs) slot) rest
  in
    trans
      Scan
      (scan
        (list_append Octet (quoted_tail xs) rest)
        (InQuotes QuotedRaw (Nil Octet) (StringSlot slot)))
      (finish finished)
      (finish xs)
      (scan_quoted_tail xs rest (Nil Octet) (StringSlot slot))
      (cong (List Octet) Scan finished xs finish (reverse_onto_finished Octet xs))

theorem scan_string
      (xs : List Octet) (rest : List Octet) (slot : Slot) (first : Bool)
    : Equal Scan
        (scan (list_append Octet (quoted xs) rest) (InGap (variant_gap slot first)))
        (after_value (accept (TextString xs) (value_slot slot first)) rest) =
  match first {
    True ↦ scan_closed_string xs rest (ArraySlot (Nil JsonText) slot);
    False ↦ scan_closed_string xs rest slot
  }

theorem scan_null
      (rest : List Octet) (slot : Slot) (first : Bool)
    : Equal Scan
        (scan (list_append Octet (render TextNull) rest) (InGap (variant_gap slot first)))
        (after_value (accept TextNull (value_slot slot first)) rest) =
  match first {
    True ↦ resume_accept TextNull (ArraySlot (Nil JsonText) slot) lower_l rest;
    False ↦ resume_accept TextNull slot lower_l rest
  }

theorem scan_boolean
      (flag : Bool) (rest : List Octet) (slot : Slot) (first : Bool)
    : Equal Scan
        (scan
          (list_append Octet (render (TextBool flag)) rest)
          (InGap (variant_gap slot first)))
        (after_value (accept (TextBool flag) (value_slot slot first)) rest) =
  match flag {
    True ↦
      match first {
        True ↦ resume_accept (TextBool True) (ArraySlot (Nil JsonText) slot) lower_e rest;
        False ↦ resume_accept (TextBool True) slot lower_e rest
      };
    False ↦
      match first {
        True ↦ resume_accept (TextBool False) (ArraySlot (Nil JsonText) slot) lower_e rest;
        False ↦ resume_accept (TextBool False) slot lower_e rest
      }
  }

-- For the induction, relate a rendered value to its effect at any value
-- slot. Nested callers keep the closing delimiter or comma in the remainder.
fn value_law (v : JsonText) : Prop =
  (rest : List Octet)
    → (slot : Slot)
    → (first : Bool)
    → IsTrue
    (text_well_formed v)
    → IsTrue
    (text_suffix_ok v rest)
    → Equal TextReadResult
    (read_from (list_append Octet (render v) rest) (InGap (variant_gap slot first)))
    (returned v (value_slot slot first) rest)

theorem from_scanned
      (xs : List Octet) (s : State) (v : JsonText) (slot : Slot) (rest : List Octet)
    : Equal Scan (scan xs s) (after_value (accept v slot) rest)
      → Equal TextReadResult (read_from xs s) (returned v slot rest) =
  cong Scan TextReadResult (scan xs s) (after_value (accept v slot) rest) observe

fn drop_octet (xs : List Octet) : List Octet =
  match xs {
    Nil ↦ Nil Octet;
    Cons h tail ↦ tail
  }

fn array_wire (xs : List JsonText) : List Octet = drop_octet (render (TextArray xs))

fn object_wire (ms : List (Pair (List Octet) JsonText)) : List Octet =
  drop_octet (render (TextObject ms))

fn array_gap (first : Bool) (xs : List JsonText) (slot : Slot) : State =
  match first {
    True ↦ InGap (ArrayStart slot);
    False ↦ InGap (ArrayAfter xs slot)
  }

fn object_gap (first : Bool) (ms : List (Pair (List Octet) JsonText)) (slot : Slot) : State =
  match first {
    True ↦ InGap (ObjectStart slot);
    False ↦ InGap (ObjectAfter ms slot)
  }

fn starting_at (a : Type) (first : Bool) (acc : List a) : List a =
  match first {
    True ↦ Nil a;
    False ↦ acc
  }

fn framed_array_wire (first : Bool) (xs : List JsonText) : List Octet =
  match first {
    True ↦ array_wire xs;
    False ↦ array_sep xs (array_wire xs)
  }

fn framed_object_wire (first : Bool) (ms : List (Pair (List Octet) JsonText)) : List Octet =
  match first {
    True ↦ object_wire ms;
    False ↦ object_sep ms (object_wire ms)
  }

fn array_law (xs : List JsonText) : Prop =
  (first : Bool)
    → (acc : List JsonText)
    → (rest : List Octet)
    → (slot : Slot)
    → IsTrue
    (text_well_formed (TextArray xs))
    → Equal TextReadResult
    (read_from (list_append Octet (framed_array_wire first xs) rest) (array_gap first acc slot))
    (returned (TextArray (reverse_onto JsonText (starting_at JsonText first acc) xs)) slot rest)

fn object_law (ms : List (Pair (List Octet) JsonText)) : Prop =
  (first : Bool)
    → (acc : List (Pair (List Octet) JsonText))
    → (rest : List Octet)
    → (slot : Slot)
    → IsTrue
    (text_well_formed (TextObject ms))
    → Equal TextReadResult
    (read_from
      (list_append Octet (framed_object_wire first ms) rest)
      (object_gap first acc slot))
    (returned
      (TextObject
        (reverse_onto
          (Pair (List Octet) JsonText)
          (starting_at (Pair (List Octet) JsonText) first acc)
          ms))
      slot
      rest)

fn parse_certificate (v : JsonText) : Prop =
  match v {
    TextNull ↦ Top;
    TextBool b ↦ Top;
    TextNumber ds ↦ Top;
    TextString s ↦ Top;
    TextArray xs ↦ array_law xs;
    TextObject ms ↦ object_law ms
  }

theorem value_from_certificate (v : JsonText) : parse_certificate v → value_law v =
  match v {
    TextNull ↦
      λp rest slot first ok suffix.
        from_scanned
          (list_append Octet (render TextNull) rest)
          (InGap (variant_gap slot first))
          TextNull
          (value_slot slot first)
          rest
          (scan_null rest slot first);
    TextBool b ↦
      λp rest slot first ok suffix.
        from_scanned
          (list_append Octet (render (TextBool b)) rest)
          (InGap (variant_gap slot first))
          (TextBool b)
          (value_slot slot first)
          rest
          (scan_boolean b rest slot first);
    TextNumber ds ↦ λp rest slot first. number_round_trip ds rest slot first;
    TextString s ↦
      λp rest slot first ok suffix.
        from_scanned
          (list_append Octet (quoted s) rest)
          (InGap (variant_gap slot first))
          (TextString s)
          (value_slot slot first)
          rest
          (scan_string s rest slot first);
    TextArray xs ↦ λp rest slot first ok suffix. begin_array_proof first xs rest slot p ok;
    TextObject ms ↦ λp rest slot first ok suffix. begin_object_proof first ms rest slot p ok
  }

theorem begin_array_proof
      (first : Bool) (xs : List JsonText) (rest : List Octet) (slot : Slot)
    : array_law xs
      → IsTrue (text_well_formed (TextArray xs))
      → Equal TextReadResult
        (read_from
          (list_append Octet (render (TextArray xs)) rest)
          (InGap (variant_gap slot first)))
        (returned (TextArray xs) (value_slot slot first) rest) =
  match first {
    True ↦ λcert ok. cert True (Nil JsonText) rest (ArraySlot (Nil JsonText) slot) ok;
    False ↦ λcert ok. cert True (Nil JsonText) rest slot ok
  }

theorem begin_object_proof
      (first : Bool) (ms : List (Pair (List Octet) JsonText)) (rest : List Octet) (slot : Slot)
    : object_law ms
      → IsTrue (text_well_formed (TextObject ms))
      → Equal TextReadResult
        (read_from
          (list_append Octet (render (TextObject ms)) rest)
          (InGap (variant_gap slot first)))
        (returned (TextObject ms) (value_slot slot first) rest) =
  match first {
    True ↦
      λcert ok.
        cert True (Nil (Pair (List Octet) JsonText)) rest (ArraySlot (Nil JsonText) slot) ok;
    False ↦ λcert ok. cert True (Nil (Pair (List Octet) JsonText)) rest slot ok
  }

theorem array_law_nil : array_law (Nil JsonText) =
  λfirst.
    match first {
      True ↦
        λacc rest slot ok.
          from_scanned
            (Cons Octet rbracket rest)
            (InGap (ArrayStart slot))
            (TextArray (Nil JsonText))
            slot
            rest
            (resume_accept (TextArray (Nil JsonText)) slot rbracket rest);
      False ↦
        λacc rest slot ok.
          let curr =
            TextArray (reverse_onto JsonText acc (Nil JsonText))
          in
            from_scanned
              (Cons Octet rbracket rest)
              (InGap (ArrayAfter acc slot))
              curr
              slot
              rest
              (resume_accept curr slot rbracket rest)
    }

theorem suffix_after_comma
      (v : JsonText)
    : (rest : List Octet) → IsTrue (text_suffix_ok v (Cons Octet comma rest)) =
  match v {
    TextNull ↦ λrest. Proved;
    TextBool b ↦ λrest. Proved;
    TextNumber ds ↦ λrest. Proved;
    TextString s ↦ λrest. Proved;
    TextArray xs ↦ λrest. Proved;
    TextObject ms ↦ λrest. Proved
  }

theorem suffix_after_rbracket
      (v : JsonText)
    : (rest : List Octet) → IsTrue (text_suffix_ok v (Cons Octet rbracket rest)) =
  match v {
    TextNull ↦ λrest. Proved;
    TextBool b ↦ λrest. Proved;
    TextNumber ds ↦ λrest. Proved;
    TextString s ↦ λrest. Proved;
    TextArray xs ↦ λrest. Proved;
    TextObject ms ↦ λrest. Proved
  }

theorem array_suffix
      (xs : List JsonText) (h : JsonText) (rest : List Octet)
    : IsTrue (text_suffix_ok h (list_append Octet (framed_array_wire False xs) rest)) =
  match xs {
    Nil ↦ suffix_after_rbracket h rest;
    Cons x tail ↦ suffix_after_comma h (list_append Octet (array_wire xs) rest)
  }

theorem array_finish_children
      (h : JsonText)
      (tail : List JsonText)
      (acc : List JsonText)
      (rest : List Octet)
      (slot : Slot)
      (ih : array_law tail)
    : IsTrue (text_well_formed (TextArray tail))
      → Equal TextReadResult
        (returned
          h
          (ArraySlot acc slot)
          (list_append Octet (framed_array_wire False tail) rest))
        (returned (TextArray (reverse_onto JsonText acc (Cons JsonText h tail))) slot rest) =
  λok. ih False (Cons JsonText h acc) rest slot ok

theorem read_assoc
      (frag : List Octet) (more : List Octet) (rest : List Octet) (start : State)
    : Equal TextReadResult
        (read_from (list_append Octet (list_append Octet frag more) rest) start)
        (read_from (list_append Octet frag (list_append Octet more rest)) start) =
  cong
    (List Octet)
    TextReadResult
    (list_append Octet (list_append Octet frag more) rest)
    (list_append Octet frag (list_append Octet more rest))
    (λxs. read_from xs start)
    ((proof assoc for list_append) Octet frag more rest)

theorem read_chain
      (w : TextReadResult) (x : TextReadResult) (y : TextReadResult) (z : TextReadResult)
    : Equal TextReadResult w x
      → Equal TextReadResult x y
      → Equal TextReadResult y z
      → Equal TextReadResult w z =
  λp q r. trans TextReadResult w x z p (trans TextReadResult x y z q r)

theorem array_law_cons
      (h : JsonText) (tail : List JsonText) (here : value_law h) (ih : array_law tail)
    : array_law (Cons JsonText h tail) =
  λfirst.
    match first {
      True ↦
        λacc rest slot ok.
          let
            hd = render h;
            more = framed_array_wire False tail;
            input = list_append Octet more rest;
            start = InGap (ArrayStart slot);
            dest = ArraySlot (Nil JsonText) slot;
            valid = text_well_formed h;
            more_valid = text_well_formed (TextArray tail)
          in
            read_chain
              (read_from (list_append Octet (list_append Octet hd more) rest) start)
              (read_from (list_append Octet hd input) start)
              (returned h dest input)
              (returned (TextArray (Cons JsonText h tail)) slot rest)
              (read_assoc hd more rest start)
              (here
                input
                slot
                True
                ((proof left for bool_and) valid more_valid ok)
                (array_suffix tail h rest))
              (array_finish_children
                h
                tail
                (Nil JsonText)
                rest
                slot
                ih
                ((proof right for bool_and) valid more_valid ok));
      False ↦
        λacc rest slot ok.
          let
            hd = render h;
            more = framed_array_wire False tail;
            input = list_append Octet more rest;
            dest = ArraySlot acc slot;
            start = InGap (ValueGap dest);
            valid = text_well_formed h;
            more_valid = text_well_formed (TextArray tail)
          in
            read_chain
              (read_from (list_append Octet (list_append Octet hd more) rest) start)
              (read_from (list_append Octet hd input) start)
              (returned h dest input)
              (returned
                (TextArray (reverse_onto JsonText acc (Cons JsonText h tail)))
                slot
                rest)
              (read_assoc hd more rest start)
              (here
                input
                dest
                False
                ((proof left for bool_and) valid more_valid ok)
                (array_suffix tail h rest))
              (array_finish_children
                h
                tail
                acc
                rest
                slot
                ih
                ((proof right for bool_and) valid more_valid ok))
    }

const Member : Type = Pair (List Octet) JsonText

theorem object_law_nil : object_law (Nil Member) =
  λfirst.
    match first {
      True ↦
        λacc rest slot ok.
          from_scanned
            (Cons Octet rbrace rest)
            (InGap (ObjectStart slot))
            (TextObject (Nil Member))
            slot
            rest
            (resume_accept (TextObject (Nil Member)) slot rbrace rest);
      False ↦
        λacc rest slot ok.
          let curr =
            TextObject (reverse_onto Member acc (Nil Member))
          in
            from_scanned
              (Cons Octet rbrace rest)
              (InGap (ObjectAfter acc slot))
              curr
              slot
              rest
              (resume_accept curr slot rbrace rest)
    }

theorem suffix_after_rbrace
      (v : JsonText)
    : (rest : List Octet) → IsTrue (text_suffix_ok v (Cons Octet rbrace rest)) =
  match v {
    TextNull ↦ λrest. Proved;
    TextBool b ↦ λrest. Proved;
    TextNumber ds ↦ λrest. Proved;
    TextString s ↦ λrest. Proved;
    TextArray xs ↦ λrest. Proved;
    TextObject ms ↦ λrest. Proved
  }

theorem object_suffix
      (ms : List Member) (v : JsonText) (rest : List Octet)
    : IsTrue (text_suffix_ok v (list_append Octet (framed_object_wire False ms) rest)) =
  match ms {
    Nil ↦ suffix_after_rbrace v rest;
    Cons m tail ↦ suffix_after_comma v (list_append Octet (object_wire ms) rest)
  }

fn field_key (m : Member) : List Octet = pair_fst (List Octet) JsonText m

fn field_value (m : Member) : JsonText = pair_snd (List Octet) JsonText m

fn key_gap (first : Bool) (acc : List Member) (slot : Slot) : State =
  match first {
    True ↦ InGap (ObjectStart slot);
    False ↦ InGap (ObjectKey acc slot)
  }

theorem scan_closed_key
      (acc : List Member) (key : List Octet) (rest : List Octet) (slot : Slot)
    : Equal Scan
        (scan
          (list_append Octet (quoted_tail key) (Cons Octet colon rest))
          (InQuotes QuotedRaw (Nil Octet) (KeySlot acc slot)))
        (scan rest (InGap (ValueGap (ObjectSlot key acc slot)))) =
  let
    finished = reverse_onto Octet (reverse_onto Octet key (Nil Octet)) (Nil Octet);
    finish : List Octet → Scan = λzs. scan rest (InGap (ValueGap (ObjectSlot zs acc slot)))
  in
    trans
      Scan
      (scan
        (list_append Octet (quoted_tail key) (Cons Octet colon rest))
        (InQuotes QuotedRaw (Nil Octet) (KeySlot acc slot)))
      (finish finished)
      (finish key)
      (scan_quoted_tail key (Cons Octet colon rest) (Nil Octet) (KeySlot acc slot))
      (cong (List Octet) Scan finished key finish (reverse_onto_finished Octet key))

theorem scan_key
      (first : Bool) (acc : List Member) (key : List Octet) (rest : List Octet) (slot : Slot)
    : Equal Scan
        (scan (list_append Octet (quoted key) (Cons Octet colon rest)) (key_gap first acc slot))
        (scan rest (InGap (ValueGap (ObjectSlot key (starting_at Member first acc) slot)))) =
  match first {
    True ↦ scan_closed_key (Nil Member) key rest slot;
    False ↦ scan_closed_key acc key rest slot
  }

theorem object_finish_values
      (m : Member)
      (tail : List Member)
      (acc : List Member)
      (rest : List Octet)
      (slot : Slot)
      (ih : object_law tail)
    : IsTrue (text_well_formed (TextObject tail))
      → Equal TextReadResult
        (returned
          (field_value m)
          (ObjectSlot (field_key m) acc slot)
          (list_append Octet (framed_object_wire False tail) rest))
        (returned (TextObject (reverse_onto Member acc (Cons Member m tail))) slot rest) =
  λok. ih False (Cons Member m acc) rest slot ok

theorem object_read_reassoc
      (key : List Octet)
      (value : List Octet)
      (more : List Octet)
      (rest : List Octet)
      (s : State)
    : Equal TextReadResult
        (read_from
          (list_append
            Octet
            (list_append Octet key (Cons Octet colon (list_append Octet value more)))
            rest)
          s)
        (read_from
          (list_append
            Octet
            key
            (Cons Octet colon (list_append Octet value (list_append Octet more rest))))
          s) =
  let
    a = list_append Octet value more;
    tail = list_append Octet more rest
  in
    trans
      TextReadResult
      (read_from (list_append Octet (list_append Octet key (Cons Octet colon a)) rest) s)
      (read_from (list_append Octet key (Cons Octet colon (list_append Octet a rest))) s)
      (read_from (list_append Octet key (Cons Octet colon (list_append Octet value tail))) s)
      (read_assoc key (Cons Octet colon a) rest s)
      (cong
        (List Octet)
        TextReadResult
        (list_append Octet a rest)
        (list_append Octet value tail)
        (λb. read_from (list_append Octet key (Cons Octet colon b)) s)
        ((proof assoc for list_append) Octet value more rest))

theorem object_law_member
      (first : Bool)
      (m : Member)
      (tail : List Member)
      (here : value_law (field_value m))
      (ih : object_law tail)
      (acc : List Member)
      (rest : List Octet)
      (slot : Slot)
    : IsTrue (text_well_formed (field_value m))
      → IsTrue (text_well_formed (TextObject tail))
      → Equal TextReadResult
        (read_from
          (list_append Octet (object_wire (Cons Member m tail)) rest)
          (key_gap first acc slot))
        (returned
          (TextObject (reverse_onto Member (starting_at Member first acc) (Cons Member m tail)))
          slot
          rest) =
  λok more_ok.
    let
      key = field_key m;
      v = field_value m;
      k = quoted key;
      h = render v;
      start = key_gap first acc slot;
      seen = starting_at Member first acc;
      more = framed_object_wire False tail;
      next = list_append Octet more rest;
      body = list_append Octet h next;
      with_key = list_append Octet k (Cons Octet colon body);
      dest = ObjectSlot key seen slot;
      want_value = InGap (ValueGap dest);
      finish = returned (TextObject (reverse_onto Member seen (Cons Member m tail))) slot rest
    in
      trans
        TextReadResult
        (read_from (list_append Octet (object_wire (Cons Member m tail)) rest) start)
        (read_from with_key start)
        finish
        (object_read_reassoc k h more rest start)
        (read_chain
          (read_from with_key start)
          (read_from body want_value)
          (returned v dest next)
          finish
          (cong
            Scan
            TextReadResult
            (scan with_key start)
            (scan body want_value)
            observe
            (scan_key first acc key body slot))
          (here next dest False ok (object_suffix tail v rest))
          (object_finish_values m tail seen rest slot ih more_ok))

theorem object_law_cons
      (m : Member)
      (tail : List Member)
      (here : value_law (field_value m))
      (ih : object_law tail)
    : object_law (Cons Member m tail) =
  λfirst.
    match first {
      True ↦ λacc rest slot ok. object_cons_with True m tail here ih acc rest slot ok;
      False ↦ λacc rest slot ok. object_cons_with False m tail here ih acc rest slot ok
    }

theorem object_cons_with
      (first : Bool)
      (m : Member)
      (tail : List Member)
      (here : value_law (field_value m))
      (ih : object_law tail)
      (acc : List Member)
      (rest : List Octet)
      (slot : Slot)
    : IsTrue (text_well_formed (TextObject (Cons Member m tail)))
      → Equal TextReadResult
        (read_from
          (list_append Octet (object_wire (Cons Member m tail)) rest)
          (key_gap first acc slot))
        (returned
          (TextObject (reverse_onto Member (starting_at Member first acc) (Cons Member m tail)))
          slot
          rest) =
  λok.
    let
      h = text_well_formed (field_value m);
      t = text_well_formed (TextObject tail)
    in
      object_law_member
        first
        m
        tail
        here
        ih
        acc
        rest
        slot
        ((proof left for bool_and) h t ok)
        ((proof right for bool_and) h t ok)

theorem certified (v : JsonText) : parse_certificate v =
  match v {
    TextNull ↦ Proved;
    TextBool b ↦ Proved;
    TextNumber ds ↦ Proved;
    TextString s ↦ Proved;
    TextArray xs ↦
      match xs {
        Nil ↦ array_law_nil;
        Cons h tail ↦
          array_law_cons
            h
            tail
            (value_from_certificate h (certified h))
            (induction hypothesis for tail)
      };
    TextObject ms ↦
      match ms {
        Nil ↦ object_law_nil;
        Cons m tail ↦
          object_law_cons
            m
            tail
            (value_from_certificate (field_value m) (induction hypothesis for m))
            (induction hypothesis for tail)
      }
  }

pub theorem read_render
      (value : JsonText) (rest : List Octet)
    : Equal Bool (text_well_formed value) True
      → Equal Bool (text_suffix_ok value rest) True
      → Equal TextReadResult (read (list_append Octet (render value) rest)) (ok_at value rest) =
  value_from_certificate value (certified value) rest RootSlot False

-- End-of-input handling happens only after scanning. If scanning a prefix
-- already finished (or hit a byte error), appending bytes cannot undo that
-- result. Otherwise the scanner continues from the saved lexical state.
fn scan_extension (prior : Scan) (extra : List Octet) : Scan =
  match prior {
    Awaiting s ↦ scan extra s;
    Scanned v rest ↦ Scanned v (list_append Octet rest extra);
    ScanError e ↦ ScanError e
  }

theorem resume_split
      (a : Advance) (o : Octet) (pre : List Octet) (post : List Octet)
    : ((s : State)
        → Equal
        Scan
        (scan (list_append Octet pre post) s)
        (scan_extension (scan pre s) post))
      → Equal Scan
        (resume a o (list_append Octet pre post))
        (scan_extension (resume a o pre) post) =
  match a {
    More next ↦ λih. ih next;
    TakeHere v ↦ λih. Refl;
    TakeBefore v ↦ λih. Refl;
    Refuse e ↦ λih. Refl
  }

theorem scan_split
      (pre : List Octet) (post : List Octet)
    : (s : State)
      → Equal Scan (scan (list_append Octet pre post) s) (scan_extension (scan pre s) post) =
  match pre {
    Nil ↦ λs. Refl;
    Cons o tail ↦ λs. resume_split (step o s) o tail post (scan_split tail post)
  }

fn composite_at_eof (v : JsonText) (rest : List Octet) : Bool =
  match rest {
    Nil ↦ text_is_composite v;
    Cons o tail ↦ False
  }

fn complete_composite (r : TextReadResult) : Bool =
  match r {
    Err e ↦ False;
    Ok p ↦
      composite_at_eof (pair_fst JsonText (List Octet) p) (pair_snd JsonText (List Octet) p)
  }

theorem extra_bytes_remain
      (rest : List Octet) (next : Octet) (post : List Octet) (v : JsonText)
    : Equal Bool (composite_at_eof v (list_append Octet rest (Cons Octet next post))) False =
  match rest {
    Nil ↦ Proved;
    Cons o tail ↦ Proved
  }

theorem no_true_if_false (b : Bool) : Equal Bool b False → IsTrue b → Bottom =
  match b {
    False ↦ λeq ok. ok;
    True ↦ λeq ok. eq
  }

theorem root_number_eof
      (p : NumberPhase) (ds : List Octet)
    : Equal Bool (complete_composite (at_end (InNumber p ds RootSlot))) False =
  match p {
    AfterSign ↦ Proved;
    LeadZero ↦ Proved;
    IntDigits ↦ Proved;
    FracStart ↦ Proved;
    FracDigits ↦ Proved;
    ExpStart ↦ Proved;
    ExpSign ↦ Proved;
    ExpDigits ↦ Proved
  }

theorem forbid_number_move
      (m : NumberMove) (o : Octet) (tail : List Octet) (ds : List Octet)
    : ((q : NumberPhase)
        → (next : List Octet)
        → Equal
        Bool
        (complete_composite (read_from tail (InNumber q next RootSlot)))
        False)
      → Equal Bool
        (complete_composite (observe (resume (number_advance m o ds RootSlot) o tail)))
        False =
  match m {
    Continue q ↦ λih. ih q (Cons Octet o ds);
    Finish ↦ λih. Proved;
    Reject ↦ λih. Proved
  }

-- A pending root number can finish only as a scalar or fail; it never
-- yields a completed composite.
theorem root_number_stays_scalar
      (input : List Octet)
    : (p : NumberPhase)
      → (ds : List Octet)
      → Equal Bool (complete_composite (read_from input (InNumber p ds RootSlot))) False =
  match input {
    Nil ↦ λp ds. root_number_eof p ds;
    Cons o tail ↦
      λp ds.
        forbid_number_move
          (phase_step p (number_byte o))
          o
          tail
          ds
          (λq next. root_number_stays_scalar tail q next)
  }

theorem pending_number_incomplete
      (slot : Slot) (p : NumberPhase) (ds : List Octet) (extra : List Octet)
    : IsTrue (complete_composite (read_from extra (InNumber p ds slot)))
      → Equal TextReadResult (at_end (InNumber p ds slot)) (err_at TextIncomplete) =
  match slot {
    RootSlot ↦
      λok.
        absurd
          (no_true_if_false
            (complete_composite (read_from extra (InNumber p ds RootSlot)))
            (root_number_stays_scalar extra p ds)
            ok);
    ArraySlot xs parent ↦ λok. Proved;
    ObjectSlot key ms parent ↦ λok. Proved
  }

theorem pending_incomplete
      (s : State) (extra : List Octet)
    : IsTrue (complete_composite (read_from extra s))
      → Equal TextReadResult (at_end s) (err_at TextIncomplete) =
  match s {
    InGap g ↦ λok. Proved;
    InLiteral lit v slot ↦ λok. Proved;
    InQuotes mode acc slot ↦ λok. Proved;
    InNumber p ds slot ↦ pending_number_incomplete slot p ds extra
  }

theorem proper_prefix_incomplete
      (p : Scan) (next : Octet) (post : List Octet)
    : IsTrue (complete_composite (observe (scan_extension p (Cons Octet next post))))
      → Equal TextReadResult (observe p) (err_at TextIncomplete) =
  match p {
    Awaiting s ↦ pending_incomplete s (Cons Octet next post);
    Scanned v rest ↦
      λok.
        absurd
          (no_true_if_false
            (composite_at_eof v (list_append Octet rest (Cons Octet next post)))
            (extra_bytes_remain rest next post v)
            ok);
    ScanError e ↦ λok. absurd ok
  }

theorem empty_suffix_ok (v : JsonText) : IsTrue (text_suffix_ok v (Nil Octet)) =
  match v {
    TextNull ↦ Proved;
    TextBool b ↦ Proved;
    TextNumber ds ↦ Proved;
    TextString xs ↦ Proved;
    TextArray xs ↦ Proved;
    TextObject ms ↦ Proved
  }

theorem closed_round_trip
      (v : JsonText)
    : IsTrue (text_well_formed v)
      → Equal TextReadResult (read (render v)) (ok_at v (Nil Octet)) =
  λok.
    let
      wire = render v;
      appended = list_append Octet wire (Nil Octet)
    in
      trans
        TextReadResult
        (read wire)
        (read appended)
        (ok_at v (Nil Octet))
        (cong
          (List Octet)
          TextReadResult
          wire
          appended
          read
          (sym (List Octet) appended wire ((proof right_unit for list_append) Octet wire)))
        (read_render v (Nil Octet) ok (empty_suffix_ok v))

theorem complete_flag_at_split
      (v : JsonText) (pre : List Octet) (extra : List Octet)
    : IsTrue (text_well_formed v)
      → IsTrue (text_is_composite v)
      → Equal (List Octet) (list_append Octet pre extra) (render v)
      → IsTrue (complete_composite (observe (scan_extension (scan pre initial) extra))) =
  λvalid composite cut.
    let
      prefix = scan pre initial;
      all = list_append Octet pre extra;
      joined = scan_extension prefix extra;
      joined_read = observe joined;
      flag = complete_composite joined_read;
      good = ok_at v (Nil Octet)
    in
      trans
        Bool
        flag
        (text_is_composite v)
        True
        (cong
          TextReadResult
          Bool
          joined_read
          good
          complete_composite
          (read_chain
            joined_read
            (read all)
            (read (render v))
            good
            (cong
              Scan
              TextReadResult
              joined
              (scan all initial)
              observe
              (sym Scan (scan all initial) joined (scan_split pre extra initial)))
            (cong (List Octet) TextReadResult all (render v) read cut)
            (closed_round_trip v valid)))
        composite

pub theorem read_render_incomplete_prefix
      (value : JsonText) (pre : List Octet) (next : Octet) (post : List Octet)
    : Equal Bool (text_well_formed value) True
      → Equal Bool (text_is_composite value) True
      → Equal (List Octet) (list_append Octet pre (Cons Octet next post)) (render value)
      → Equal TextReadResult (read pre) (err_at TextIncomplete) =
  λvalid composite cut.
    proper_prefix_incomplete
      (scan pre initial)
      next
      post
      (complete_flag_at_split value pre (Cons Octet next post) valid composite cut)
```

## Using it

Import `read` and `render` alongside the `JsonText` and `TextError`
constructors. For example, reading the bytes for `{"k":1}` followed by
`2C 00` returns a `TextObject` with one key `6B` and one `TextNumber`
with spelling `31`, leaving `2C 00` in the remainder. To require a whole
JSON body, also check that the returned remainder contains only JSON
whitespace. The codec does not inspect the suffix of a completed value.

A number leaf keeps its spelling exactly: `1E+2` reads as the four octets
`31 45 2B 32` and renders back to them, and `-0.0` stays distinct from `0`.
A cut spelling such as `1.` or `1e+` at the end of input is incomplete,
while `.5`, `01.5` and `1.e5` are unexpected at the first bad octet.

Rendering `TextString` with the single octet `00` emits `"\u0000"`.
Rendering a number keeps its bytes even if the caller supplied an invalid
number spelling. Use `text_well_formed` to test the domain of the laws.
`number_has_marker` tells an integral spelling from one with a fraction or
exponent, and `ensure_fraction` appends `.0` to a spelling that has neither;
neither helper validates its input.

## Laws & proofs

- `read_render`: for a structurally well-formed value and an admissible
  suffix, reading the rendering followed by that suffix returns the exact
  value and suffix. The proof simulates the scanner at a general return
  slot. It uses structural induction on arrays and ordered member lists,
  a separate induction on the emitted pieces of a quoted string, and one
  induction over a number spelling through the phase table.
- `read_render_incomplete_prefix`: every strict prefix of a rendered
  well-formed composite is incomplete. Splitting the scan at the cut
  shows that early success would leave at least the missing tail and an
  earlier error would persist. A pending root number, in any phase, can
  complete only as a scalar, so that EOF exception cannot explain a
  composite success.
- `ensure_fraction_marked`: the output of `ensure_fraction` always has a
  marker. An appended `.0` supplies one, by induction over the spelling
  in front of it.

## Design notes

Each transition consumes one octet or finishes the scan. A boundary octet
following a nested number is interpreted by the enclosing structural state
in the same transition. At the root a regular number boundary is retained.
The reader distinguishes its lexical modes from its container slots so EOF
can accept a root number without accepting a cut composite.

The number grammar is one private table from a phase and an octet class to
the next phase, a finish or a refusal. The scanner steps through it, and
`text_well_formed` runs the same table over a whole leaf, so the proof of
`read_render` needs one number induction rather than one per grammar part.
A `+` is a number octet only directly after an exponent marker; elsewhere,
like `-` after a complete number, it ends the number.

A Unicode escape uses four structural nibbles. The decoder selects the
shortest byte shape for a non-surrogate scalar. For a surrogate pair it
concatenates the two ten-bit payloads, adds `0x10000` by incrementing the
upper bits, and lays out the four UTF-8 octets. Raw non-control octets do
not use this path. The scanner uses ordered list accumulators with append;
this preserves spelling and order but does not give linear-time copying for
long leaves or long member lists. The package makes no streaming or raw
UTF-8 validation claim.

## References

- [Ken specification, §71.2](../../../../spec/50-stdlib/71-serialization.md#2-json-text-codec)
  — the byte-plane contract, the number grammar and the completion laws.
- [JSON text conformance seed](../../../../conformance/stdlib/serialization/seed-json-text.md)
  — byte-level reader and writer controls.
- [RFC 8259](https://www.rfc-editor.org/rfc/rfc8259) — the JSON grammar and
  string escape spellings. The Ken contract interprets unescaped strings as
  octets.

## Trust & derivation

`Octet` comes from `Protocol.Encoding.Varint`; the implementation and proofs
use structural data, list append, Boolean operations, and equality transport.
Loading the codec adds no trusted identity after its providers are loaded.
The [elaborator checks](../../../../crates/ken-elaborator/tests/cat_serialization_json_text.rs)
compare those exact identity sets, walk the checked bodies and transitive
constant dependencies of all three theorems, and reject a control proof that
reaches the inherited String retraction through a helper. Neither that axiom
nor the inherited `ord_int_*` axioms are dependencies of the public laws.
The same test target also checks the open law signatures and exercises the
seed against independent expected octets, values, and refusals.
