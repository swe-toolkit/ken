# Base32 encoding

`base32_encode` writes octets as standard Base32 text. `base32_decode`
accepts exactly the spellings that the encoder writes.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

Base32 represents arbitrary octets with a small alphabet of uppercase
ASCII letters and digits. The text has one spelling per payload, so
comparing two accepted texts is sufficient to compare their payloads.
The command-line client handles line wrapping and normalization; this
package works on the unwrapped text itself.

## 2. Definition

The three operations work with the structural `Octet` from Varint. A
full group of five payload octets writes eight alphabet values. A short
final group writes only the values reached by payload bits and fills out
the group with `=`. The decoder classifies eight text octets at a time
and passes the classification, remaining text, and its decoding to
`decode_group`. The group count follows the same five-cell recursion.

```ken
import Core.Logic.Transport (cong, trans)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (mul)

import Protocol.Encoding.Varint (Octet, MkOctet)

pub fn base32_encode (bytes : List Octet) : List Octet =
  match bytes {
    Nil ↦ Nil Octet;
    Cons a after_a ↦
      match after_a {
        Nil ↦
          cells
            (alphabet (cut_1 a))
            (alphabet (cut_2 a zero_octet))
            (pad_octet)
            (pad_octet)
            (pad_octet)
            (pad_octet)
            (pad_octet)
            (pad_octet)
            (Nil Octet);
        Cons b after_b ↦
          match after_b {
            Nil ↦
              cells
                (alphabet (cut_1 a))
                (alphabet (cut_2 a b))
                (alphabet (cut_3 b))
                (alphabet (cut_4 b zero_octet))
                (pad_octet)
                (pad_octet)
                (pad_octet)
                (pad_octet)
                (Nil Octet);
            Cons c after_c ↦
              match after_c {
                Nil ↦
                  cells
                    (alphabet (cut_1 a))
                    (alphabet (cut_2 a b))
                    (alphabet (cut_3 b))
                    (alphabet (cut_4 b c))
                    (alphabet (cut_5 c zero_octet))
                    (pad_octet)
                    (pad_octet)
                    (pad_octet)
                    (Nil Octet);
                Cons d after_d ↦
                  match after_d {
                    Nil ↦
                      cells
                        (alphabet (cut_1 a))
                        (alphabet (cut_2 a b))
                        (alphabet (cut_3 b))
                        (alphabet (cut_4 b c))
                        (alphabet (cut_5 c d))
                        (alphabet (cut_6 d))
                        (alphabet (cut_7 d zero_octet))
                        (pad_octet)
                        (Nil Octet);
                    Cons e after_e ↦
                      cells
                        (alphabet (cut_1 a))
                        (alphabet (cut_2 a b))
                        (alphabet (cut_3 b))
                        (alphabet (cut_4 b c))
                        (alphabet (cut_5 c d))
                        (alphabet (cut_6 d))
                        (alphabet (cut_7 d e))
                        (alphabet (cut_8 e))
                        (base32_encode after_e)
                  }
              }
          }
      }
  }

pub fn base32_decode (text : List Octet) : Option (List Octet) =
  match text {
    Nil ↦ Some (List Octet) (Nil Octet);
    Cons t1 after_t1 ↦
      match after_t1 {
        Nil ↦ None (List Octet);
        Cons t2 after_t2 ↦
          match after_t2 {
            Nil ↦ None (List Octet);
            Cons t3 after_t3 ↦
              match after_t3 {
                Nil ↦ None (List Octet);
                Cons t4 after_t4 ↦
                  match after_t4 {
                    Nil ↦ None (List Octet);
                    Cons t5 after_t5 ↦
                      match after_t5 {
                        Nil ↦ None (List Octet);
                        Cons t6 after_t6 ↦
                          match after_t6 {
                            Nil ↦ None (List Octet);
                            Cons t7 after_t7 ↦
                              match after_t7 {
                                Nil ↦ None (List Octet);
                                Cons t8 after_t8 ↦
                                  decode_group
                                    (symbol_of t1)
                                    (symbol_of t2)
                                    (symbol_of t3)
                                    (symbol_of t4)
                                    (symbol_of t5)
                                    (symbol_of t6)
                                    (symbol_of t7)
                                    (symbol_of t8)
                                    after_t8
                                    (base32_decode after_t8)
                              }
                          }
                      }
                  }
              }
          }
      }
  }

pub fn base32_quanta (n : Nat) : Nat =
  match n {
    Zero ↦ Zero;
    Suc after_a ↦
      match after_a {
        Zero ↦ Suc Zero;
        Suc after_b ↦
          match after_b {
            Zero ↦ Suc Zero;
            Suc after_c ↦
              match after_c {
                Zero ↦ Suc Zero;
                Suc after_d ↦
                  match after_d {
                    Zero ↦ Suc Zero;
                    Suc after_e ↦ Suc (base32_quanta after_e)
                  }
              }
          }
      }
  }
```

### Completion laws

Recovery cancels the two bit wirings after undoing the alphabet lookup.
The full case invokes recovery on the remaining payload; the short
cases compute because the absent neighbours supply zero fill.

For length, the empty and short cases compute. In the full case
`length` removes eight cells, `base32_quanta` removes five successors,
and `mul` by eight computes to eight successors over the recursive
product. One `cong` lifts the induction hypothesis under those eight
successors. There are no auxiliary `length` or `mul` lemmas.

Strictness delegates to the inverse proof for a text list below.

```ken
pub theorem base32_decode_encode
      (xs : List Octet)
    : Equal (Option (List Octet)) (base32_decode (base32_encode xs)) (Some (List Octet) (xs)) =
  match xs {
    Nil ↦ Proved;
    Cons a after_a ↦
      match after_a {
        Nil ↦
          match a {
            MkOctet a0 a1 a2 a3 a4 a5 a6 a7 ↦
              let
                octet_a = MkOctet a0 a1 a2 a3 a4 a5 a6 a7;
                q1 = cut_1 octet_a;
                q2 = cut_2 octet_a zero_octet
              in
                group_bridge
                  (symbol_of (alphabet q1))
                  (symbol_of (alphabet q2))
                  (symbol_of pad_octet)
                  (symbol_of pad_octet)
                  (symbol_of pad_octet)
                  (symbol_of pad_octet)
                  (symbol_of pad_octet)
                  (symbol_of pad_octet)
                  (Some (List Octet) (Nil Octet))
                  (SymbolValue q1)
                  (SymbolValue q2)
                  SymbolPad
                  SymbolPad
                  SymbolPad
                  SymbolPad
                  SymbolPad
                  SymbolPad
                  (Some (List Octet) ((Nil Octet)))
                  (Nil Octet)
                  (symbol_of_alphabet q1)
                  (symbol_of_alphabet q2)
                  Proved
                  Proved
                  Proved
                  Proved
                  Proved
                  Proved
                  Proved
          };
        Cons b after_b ↦
          match after_b {
            Nil ↦
              match a {
                MkOctet a0 a1 a2 a3 a4 a5 a6 a7 ↦
                  match b {
                    MkOctet b0 b1 b2 b3 b4 b5 b6 b7 ↦
                      let
                        octet_a = MkOctet a0 a1 a2 a3 a4 a5 a6 a7;
                        octet_b = MkOctet b0 b1 b2 b3 b4 b5 b6 b7;
                        q1 = cut_1 octet_a;
                        q2 = cut_2 octet_a octet_b;
                        q3 = cut_3 octet_b;
                        q4 = cut_4 octet_b zero_octet
                      in
                        group_bridge
                          (symbol_of (alphabet q1))
                          (symbol_of (alphabet q2))
                          (symbol_of (alphabet q3))
                          (symbol_of (alphabet q4))
                          (symbol_of pad_octet)
                          (symbol_of pad_octet)
                          (symbol_of pad_octet)
                          (symbol_of pad_octet)
                          (Some (List Octet) (Nil Octet))
                          (SymbolValue q1)
                          (SymbolValue q2)
                          (SymbolValue q3)
                          (SymbolValue q4)
                          SymbolPad
                          SymbolPad
                          SymbolPad
                          SymbolPad
                          (Some (List Octet) ((Nil Octet)))
                          (Nil Octet)
                          (symbol_of_alphabet q1)
                          (symbol_of_alphabet q2)
                          (symbol_of_alphabet q3)
                          (symbol_of_alphabet q4)
                          Proved
                          Proved
                          Proved
                          Proved
                          Proved
                  }
              };
            Cons c after_c ↦
              match after_c {
                Nil ↦
                  match a {
                    MkOctet a0 a1 a2 a3 a4 a5 a6 a7 ↦
                      match b {
                        MkOctet b0 b1 b2 b3 b4 b5 b6 b7 ↦
                          match c {
                            MkOctet c0 c1 c2 c3 c4 c5 c6 c7 ↦
                              let
                                octet_a = MkOctet a0 a1 a2 a3 a4 a5 a6 a7;
                                octet_b = MkOctet b0 b1 b2 b3 b4 b5 b6 b7;
                                octet_c = MkOctet c0 c1 c2 c3 c4 c5 c6 c7;
                                q1 = cut_1 octet_a;
                                q2 = cut_2 octet_a octet_b;
                                q3 = cut_3 octet_b;
                                q4 = cut_4 octet_b octet_c;
                                q5 = cut_5 octet_c zero_octet
                              in
                                group_bridge
                                  (symbol_of (alphabet q1))
                                  (symbol_of (alphabet q2))
                                  (symbol_of (alphabet q3))
                                  (symbol_of (alphabet q4))
                                  (symbol_of (alphabet q5))
                                  (symbol_of pad_octet)
                                  (symbol_of pad_octet)
                                  (symbol_of pad_octet)
                                  (Some (List Octet) (Nil Octet))
                                  (SymbolValue q1)
                                  (SymbolValue q2)
                                  (SymbolValue q3)
                                  (SymbolValue q4)
                                  (SymbolValue q5)
                                  SymbolPad
                                  SymbolPad
                                  SymbolPad
                                  (Some (List Octet) ((Nil Octet)))
                                  (Nil Octet)
                                  (symbol_of_alphabet q1)
                                  (symbol_of_alphabet q2)
                                  (symbol_of_alphabet q3)
                                  (symbol_of_alphabet q4)
                                  (symbol_of_alphabet q5)
                                  Proved
                                  Proved
                                  Proved
                                  Proved
                          }
                      }
                  };
                Cons d after_d ↦
                  match after_d {
                    Nil ↦
                      match a {
                        MkOctet a0 a1 a2 a3 a4 a5 a6 a7 ↦
                          match b {
                            MkOctet b0 b1 b2 b3 b4 b5 b6 b7 ↦
                              match c {
                                MkOctet c0 c1 c2 c3 c4 c5 c6 c7 ↦
                                  match d {
                                    MkOctet d0 d1 d2 d3 d4 d5 d6 d7 ↦
                                      let
                                        octet_a = MkOctet a0 a1 a2 a3 a4 a5 a6 a7;
                                        octet_b = MkOctet b0 b1 b2 b3 b4 b5 b6 b7;
                                        octet_c = MkOctet c0 c1 c2 c3 c4 c5 c6 c7;
                                        octet_d = MkOctet d0 d1 d2 d3 d4 d5 d6 d7;
                                        q1 = cut_1 octet_a;
                                        q2 = cut_2 octet_a octet_b;
                                        q3 = cut_3 octet_b;
                                        q4 = cut_4 octet_b octet_c;
                                        q5 = cut_5 octet_c octet_d;
                                        q6 = cut_6 octet_d;
                                        q7 = cut_7 octet_d zero_octet
                                      in
                                        group_bridge
                                          (symbol_of (alphabet q1))
                                          (symbol_of (alphabet q2))
                                          (symbol_of (alphabet q3))
                                          (symbol_of (alphabet q4))
                                          (symbol_of (alphabet q5))
                                          (symbol_of (alphabet q6))
                                          (symbol_of (alphabet q7))
                                          (symbol_of pad_octet)
                                          (Some (List Octet) (Nil Octet))
                                          (SymbolValue q1)
                                          (SymbolValue q2)
                                          (SymbolValue q3)
                                          (SymbolValue q4)
                                          (SymbolValue q5)
                                          (SymbolValue q6)
                                          (SymbolValue q7)
                                          SymbolPad
                                          (Some (List Octet) ((Nil Octet)))
                                          (Nil Octet)
                                          (symbol_of_alphabet q1)
                                          (symbol_of_alphabet q2)
                                          (symbol_of_alphabet q3)
                                          (symbol_of_alphabet q4)
                                          (symbol_of_alphabet q5)
                                          (symbol_of_alphabet q6)
                                          (symbol_of_alphabet q7)
                                          Proved
                                          Proved
                                  }
                              }
                          }
                      };
                    Cons e after_e ↦
                      match a {
                        MkOctet a0 a1 a2 a3 a4 a5 a6 a7 ↦
                          match b {
                            MkOctet b0 b1 b2 b3 b4 b5 b6 b7 ↦
                              match c {
                                MkOctet c0 c1 c2 c3 c4 c5 c6 c7 ↦
                                  match d {
                                    MkOctet d0 d1 d2 d3 d4 d5 d6 d7 ↦
                                      match e {
                                        MkOctet e0 e1 e2 e3 e4 e5 e6 e7 ↦
                                          let
                                            octet_a = MkOctet a0 a1 a2 a3 a4 a5 a6 a7;
                                            octet_b = MkOctet b0 b1 b2 b3 b4 b5 b6 b7;
                                            octet_c = MkOctet c0 c1 c2 c3 c4 c5 c6 c7;
                                            octet_d = MkOctet d0 d1 d2 d3 d4 d5 d6 d7;
                                            octet_e = MkOctet e0 e1 e2 e3 e4 e5 e6 e7;
                                            q1 = cut_1 octet_a;
                                            q2 = cut_2 octet_a octet_b;
                                            q3 = cut_3 octet_b;
                                            q4 = cut_4 octet_b octet_c;
                                            q5 = cut_5 octet_c octet_d;
                                            q6 = cut_6 octet_d;
                                            q7 = cut_7 octet_d octet_e;
                                            q8 = cut_8 octet_e
                                          in
                                            group_bridge
                                              (symbol_of (alphabet q1))
                                              (symbol_of (alphabet q2))
                                              (symbol_of (alphabet q3))
                                              (symbol_of (alphabet q4))
                                              (symbol_of (alphabet q5))
                                              (symbol_of (alphabet q6))
                                              (symbol_of (alphabet q7))
                                              (symbol_of (alphabet q8))
                                              (base32_decode (base32_encode after_e))
                                              (SymbolValue q1)
                                              (SymbolValue q2)
                                              (SymbolValue q3)
                                              (SymbolValue q4)
                                              (SymbolValue q5)
                                              (SymbolValue q6)
                                              (SymbolValue q7)
                                              (SymbolValue q8)
                                              (Some (List Octet) (after_e))
                                              (base32_encode after_e)
                                              (symbol_of_alphabet q1)
                                              (symbol_of_alphabet q2)
                                              (symbol_of_alphabet q3)
                                              (symbol_of_alphabet q4)
                                              (symbol_of_alphabet q5)
                                              (symbol_of_alphabet q6)
                                              (symbol_of_alphabet q7)
                                              (symbol_of_alphabet q8)
                                              (base32_decode_encode after_e)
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

pub theorem base32_encode_length
      (xs : List Octet)
    : Equal Nat
        (length Octet (base32_encode xs))
        (mul
          (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero))))))))
          (base32_quanta (length Octet xs))) =
  match xs {
    Nil ↦ Proved;
    Cons a after_a ↦
      match after_a {
        Nil ↦ Proved;
        Cons b after_b ↦
          match after_b {
            Nil ↦ Proved;
            Cons c after_c ↦
              match after_c {
                Nil ↦ Proved;
                Cons d after_d ↦
                  match after_d {
                    Nil ↦ Proved;
                    Cons e after_e ↦
                      cong
                        Nat
                        Nat
                        (length Octet (base32_encode after_e))
                        (mul
                          (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero))))))))
                          (base32_quanta (length Octet after_e)))
                        (λn. Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc n))))))))
                        (base32_encode_length after_e)
                  }
              }
          }
      }
  }

pub theorem base32_encode_decode
      (text : List Octet)
      (xs : List Octet)
      (h : Equal (Option (List Octet)) (base32_decode text) (Some (List Octet) (xs)))
    : Equal (List Octet) (base32_encode xs) (text) =
  decoded_text_respelled text xs h
```

### Group decision

A `Quintet` holds five Boolean fields from the most to the least
significant bit. `Symbol` distinguishes an alphabet value, pad, and a
bad octet. `cells` builds the eight text positions and attaches the
remaining text. `decode_group` makes one structural decision over all
eight symbols: positions 1 and 2 require values; the first pad can only
be at position 3, 5, 6, or 8. Once it sees a pad the tree requires pads
through position 8 and no remaining text. Each tail accepts only when
its separate fill check is true. A full group prepends five octets only
if the remaining text also decodes successfully.

```ken
data Quintet : Type where {
  MkQuintet : Bool → Bool → Bool → Bool → Bool → Quintet
}

data Symbol : Type where {
  SymbolValue : Quintet → Symbol;
  SymbolPad : Symbol;
  SymbolBad : Symbol
}

const zero_octet : Octet = MkOctet False False False False False False False False

const pad_octet : Octet = MkOctet True False True True True True False False

fn cells
      (t1 : Octet)
      (t2 : Octet)
      (t3 : Octet)
      (t4 : Octet)
      (t5 : Octet)
      (t6 : Octet)
      (t7 : Octet)
      (t8 : Octet)
      (rest : List Octet)
    : List Octet =
  Cons
    Octet
    (t1)
    (Cons
      Octet
      (t2)
      (Cons
        Octet
        (t3)
        (Cons
          Octet
          (t4)
          (Cons Octet (t5) (Cons Octet (t6) (Cons Octet (t7) (Cons Octet (t8) (rest))))))))

fn decode_group
      (c1 : Symbol)
      (c2 : Symbol)
      (c3 : Symbol)
      (c4 : Symbol)
      (c5 : Symbol)
      (c6 : Symbol)
      (c7 : Symbol)
      (c8 : Symbol)
      (rest : List Octet)
      (later : Option (List Octet))
    : Option (List Octet) =
  match c1 {
    SymbolValue q1 ↦
      match c2 {
        SymbolValue q2 ↦
          match c3 {
            SymbolValue q3 ↦
              match c4 {
                SymbolValue q4 ↦
                  match c5 {
                    SymbolValue q5 ↦
                      match c6 {
                        SymbolValue q6 ↦
                          match c7 {
                            SymbolValue q7 ↦
                              match c8 {
                                SymbolValue q8 ↦ full_group q1 q2 q3 q4 q5 q6 q7 q8 later;
                                SymbolPad ↦
                                  match rest {
                                    Nil ↦
                                      four_octet_tail (low_three_clear q7) q1 q2 q3 q4 q5 q6 q7;
                                    Cons _ _ ↦ None (List Octet)
                                  };
                                SymbolBad ↦ None (List Octet)
                              };
                            SymbolPad ↦ None (List Octet);
                            SymbolBad ↦ None (List Octet)
                          };
                        SymbolPad ↦
                          match c7 {
                            SymbolPad ↦
                              match c8 {
                                SymbolPad ↦
                                  match rest {
                                    Nil ↦ three_octet_tail (low_one_clear q5) q1 q2 q3 q4 q5;
                                    Cons _ _ ↦ None (List Octet)
                                  };
                                SymbolValue _ ↦ None (List Octet);
                                SymbolBad ↦ None (List Octet)
                              };
                            SymbolValue _ ↦ None (List Octet);
                            SymbolBad ↦ None (List Octet)
                          };
                        SymbolBad ↦ None (List Octet)
                      };
                    SymbolPad ↦
                      match c6 {
                        SymbolPad ↦
                          match c7 {
                            SymbolPad ↦
                              match c8 {
                                SymbolPad ↦
                                  match rest {
                                    Nil ↦ two_octet_tail (low_four_clear q4) q1 q2 q3 q4;
                                    Cons _ _ ↦ None (List Octet)
                                  };
                                SymbolValue _ ↦ None (List Octet);
                                SymbolBad ↦ None (List Octet)
                              };
                            SymbolValue _ ↦ None (List Octet);
                            SymbolBad ↦ None (List Octet)
                          };
                        SymbolValue _ ↦ None (List Octet);
                        SymbolBad ↦ None (List Octet)
                      };
                    SymbolBad ↦ None (List Octet)
                  };
                SymbolPad ↦ None (List Octet);
                SymbolBad ↦ None (List Octet)
              };
            SymbolPad ↦
              match c4 {
                SymbolPad ↦
                  match c5 {
                    SymbolPad ↦
                      match c6 {
                        SymbolPad ↦
                          match c7 {
                            SymbolPad ↦
                              match c8 {
                                SymbolPad ↦
                                  match rest {
                                    Nil ↦ one_octet_tail (low_two_clear q2) q1 q2;
                                    Cons _ _ ↦ None (List Octet)
                                  };
                                SymbolValue _ ↦ None (List Octet);
                                SymbolBad ↦ None (List Octet)
                              };
                            SymbolValue _ ↦ None (List Octet);
                            SymbolBad ↦ None (List Octet)
                          };
                        SymbolValue _ ↦ None (List Octet);
                        SymbolBad ↦ None (List Octet)
                      };
                    SymbolValue _ ↦ None (List Octet);
                    SymbolBad ↦ None (List Octet)
                  };
                SymbolValue _ ↦ None (List Octet);
                SymbolBad ↦ None (List Octet)
              };
            SymbolBad ↦ None (List Octet)
          };
        SymbolPad ↦ None (List Octet);
        SymbolBad ↦ None (List Octet)
      };
    SymbolPad ↦ None (List Octet);
    SymbolBad ↦ None (List Octet)
  }

fn full_group
      (q1 : Quintet)
      (q2 : Quintet)
      (q3 : Quintet)
      (q4 : Quintet)
      (q5 : Quintet)
      (q6 : Quintet)
      (q7 : Quintet)
      (q8 : Quintet)
      (later : Option (List Octet))
    : Option (List Octet) =
  match later {
    None ↦ None (List Octet);
    Some ys ↦
      Some
        (List Octet)
        (Cons
          Octet
          (join_1 q1 q2)
          (Cons
            Octet
            (join_2 q2 q3 q4)
            (Cons
              Octet
              (join_3 q4 q5)
              (Cons Octet (join_4 q5 q6 q7) (Cons Octet (join_5 q7 q8) (ys))))))
  }

fn one_octet_tail (clear : Bool) (q1 : Quintet) (q2 : Quintet) : Option (List Octet) =
  match clear {
    False ↦ None (List Octet);
    True ↦ Some (List Octet) (Cons Octet (join_1 q1 q2) (Nil Octet))
  }

fn two_octet_tail
      (clear : Bool) (q1 : Quintet) (q2 : Quintet) (q3 : Quintet) (q4 : Quintet)
    : Option (List Octet) =
  match clear {
    False ↦ None (List Octet);
    True ↦
      Some (List Octet) (Cons Octet (join_1 q1 q2) (Cons Octet (join_2 q2 q3 q4) (Nil Octet)))
  }

fn three_octet_tail
      (clear : Bool) (q1 : Quintet) (q2 : Quintet) (q3 : Quintet) (q4 : Quintet) (q5 : Quintet)
    : Option (List Octet) =
  match clear {
    False ↦ None (List Octet);
    True ↦
      Some
        (List Octet)
        (Cons
          Octet
          (join_1 q1 q2)
          (Cons Octet (join_2 q2 q3 q4) (Cons Octet (join_3 q4 q5) (Nil Octet))))
  }

fn four_octet_tail
      (clear : Bool)
      (q1 : Quintet)
      (q2 : Quintet)
      (q3 : Quintet)
      (q4 : Quintet)
      (q5 : Quintet)
      (q6 : Quintet)
      (q7 : Quintet)
    : Option (List Octet) =
  match clear {
    False ↦ None (List Octet);
    True ↦
      Some
        (List Octet)
        (Cons
          Octet
          (join_1 q1 q2)
          (Cons
            Octet
            (join_2 q2 q3 q4)
            (Cons Octet (join_3 q4 q5) (Cons Octet (join_4 q5 q6 q7) (Nil Octet)))))
  }
```

### Bit wiring and fill checks

The carrier `MkOctet` takes bits from least to most significant. The
cuts read consecutive five-bit slices in the opposite order, across
octet boundaries as needed. The joins collect consecutive eight-bit
slices from the quintets, reversing each slice to build the octet. The
required low bits are checked before a short tail discards them.

```ken
fn cut_1 (a : Octet) : Quintet =
  match a {
    MkOctet _ _ _ a3 a4 a5 a6 a7 ↦ MkQuintet a7 a6 a5 a4 a3
  }

fn cut_2 (a : Octet) (b : Octet) : Quintet =
  match a {
    MkOctet a0 a1 a2 _ _ _ _ _ ↦
      match b {
        MkOctet _ _ _ _ _ _ b6 b7 ↦ MkQuintet a2 a1 a0 b7 b6
      }
  }

fn cut_3 (b : Octet) : Quintet =
  match b {
    MkOctet _ b1 b2 b3 b4 b5 _ _ ↦ MkQuintet b5 b4 b3 b2 b1
  }

fn cut_4 (b : Octet) (c : Octet) : Quintet =
  match b {
    MkOctet b0 _ _ _ _ _ _ _ ↦
      match c {
        MkOctet _ _ _ _ c4 c5 c6 c7 ↦ MkQuintet b0 c7 c6 c5 c4
      }
  }

fn cut_5 (c : Octet) (d : Octet) : Quintet =
  match c {
    MkOctet c0 c1 c2 c3 _ _ _ _ ↦
      match d {
        MkOctet _ _ _ _ _ _ _ d7 ↦ MkQuintet c3 c2 c1 c0 d7
      }
  }

fn cut_6 (d : Octet) : Quintet =
  match d {
    MkOctet _ _ d2 d3 d4 d5 d6 _ ↦ MkQuintet d6 d5 d4 d3 d2
  }

fn cut_7 (d : Octet) (e : Octet) : Quintet =
  match d {
    MkOctet d0 d1 _ _ _ _ _ _ ↦
      match e {
        MkOctet _ _ _ _ _ e5 e6 e7 ↦ MkQuintet d1 d0 e7 e6 e5
      }
  }

fn cut_8 (e : Octet) : Quintet =
  match e {
    MkOctet e0 e1 e2 e3 e4 _ _ _ ↦ MkQuintet e4 e3 e2 e1 e0
  }

fn join_1 (q1 : Quintet) (q2 : Quintet) : Octet =
  match q1 {
    MkQuintet q1_0 q1_1 q1_2 q1_3 q1_4 ↦
      match q2 {
        MkQuintet q2_0 q2_1 q2_2 _ _ ↦ MkOctet q2_2 q2_1 q2_0 q1_4 q1_3 q1_2 q1_1 q1_0
      }
  }

fn join_2 (q2 : Quintet) (q3 : Quintet) (q4 : Quintet) : Octet =
  match q2 {
    MkQuintet _ _ _ q2_3 q2_4 ↦
      match q3 {
        MkQuintet q3_0 q3_1 q3_2 q3_3 q3_4 ↦
          match q4 {
            MkQuintet q4_0 _ _ _ _ ↦ MkOctet q4_0 q3_4 q3_3 q3_2 q3_1 q3_0 q2_4 q2_3
          }
      }
  }

fn join_3 (q4 : Quintet) (q5 : Quintet) : Octet =
  match q4 {
    MkQuintet _ q4_1 q4_2 q4_3 q4_4 ↦
      match q5 {
        MkQuintet q5_0 q5_1 q5_2 q5_3 _ ↦ MkOctet q5_3 q5_2 q5_1 q5_0 q4_4 q4_3 q4_2 q4_1
      }
  }

fn join_4 (q5 : Quintet) (q6 : Quintet) (q7 : Quintet) : Octet =
  match q5 {
    MkQuintet _ _ _ _ q5_4 ↦
      match q6 {
        MkQuintet q6_0 q6_1 q6_2 q6_3 q6_4 ↦
          match q7 {
            MkQuintet q7_0 q7_1 _ _ _ ↦ MkOctet q7_1 q7_0 q6_4 q6_3 q6_2 q6_1 q6_0 q5_4
          }
      }
  }

fn join_5 (q7 : Quintet) (q8 : Quintet) : Octet =
  match q7 {
    MkQuintet _ _ q7_2 q7_3 q7_4 ↦
      match q8 {
        MkQuintet q8_0 q8_1 q8_2 q8_3 q8_4 ↦ MkOctet q8_4 q8_3 q8_2 q8_1 q8_0 q7_4 q7_3 q7_2
      }
  }

fn low_two_clear (q : Quintet) : Bool =
  match q {
    MkQuintet _ _ _ q_3 q_4 ↦
      match q_3 {
        False ↦
          match q_4 {
            False ↦ True;
            True ↦ False
          };
        True ↦ False
      }
  }

fn low_four_clear (q : Quintet) : Bool =
  match q {
    MkQuintet _ q_1 q_2 q_3 q_4 ↦
      match q_1 {
        False ↦
          match q_2 {
            False ↦
              match q_3 {
                False ↦
                  match q_4 {
                    False ↦ True;
                    True ↦ False
                  };
                True ↦ False
              };
            True ↦ False
          };
        True ↦ False
      }
  }

fn low_one_clear (q : Quintet) : Bool =
  match q {
    MkQuintet _ _ _ _ q_4 ↦
      match q_4 {
        False ↦ True;
        True ↦ False
      }
  }

fn low_three_clear (q : Quintet) : Bool =
  match q {
    MkQuintet _ _ q_2 q_3 q_4 ↦
      match q_2 {
        False ↦
          match q_3 {
            False ↦
              match q_4 {
                False ↦ True;
                True ↦ False
              };
            True ↦ False
          };
        True ↦ False
      }
  }
```

### Alphabet and classification

The alphabet decision follows five bits to one of 32 ASCII octets. The
classifier follows the octet bits and returns bad as soon as no alphabet
value or pad has that prefix. The two finite proofs establish that
classifying an alphabet spelling recovers its quintet, and that a
classified value or pad has the corresponding spelling. The spelling
helper returns the original octet for a bad symbol, but the group
strictness proof rules out that case for accepted input.

```ken
fn alphabet (q : Quintet) : Octet =
  match q {
    MkQuintet q_0 q_1 q_2 q_3 q_4 ↦
      match q_0 {
        False ↦
          match q_1 {
            False ↦
              match q_2 {
                False ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ MkOctet True False False False False False True False;
                        True ↦ MkOctet False True False False False False True False
                      };
                    True ↦
                      match q_4 {
                        False ↦ MkOctet True True False False False False True False;
                        True ↦ MkOctet False False True False False False True False
                      }
                  };
                True ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ MkOctet True False True False False False True False;
                        True ↦ MkOctet False True True False False False True False
                      };
                    True ↦
                      match q_4 {
                        False ↦ MkOctet True True True False False False True False;
                        True ↦ MkOctet False False False True False False True False
                      }
                  }
              };
            True ↦
              match q_2 {
                False ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ MkOctet True False False True False False True False;
                        True ↦ MkOctet False True False True False False True False
                      };
                    True ↦
                      match q_4 {
                        False ↦ MkOctet True True False True False False True False;
                        True ↦ MkOctet False False True True False False True False
                      }
                  };
                True ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ MkOctet True False True True False False True False;
                        True ↦ MkOctet False True True True False False True False
                      };
                    True ↦
                      match q_4 {
                        False ↦ MkOctet True True True True False False True False;
                        True ↦ MkOctet False False False False True False True False
                      }
                  }
              }
          };
        True ↦
          match q_1 {
            False ↦
              match q_2 {
                False ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ MkOctet True False False False True False True False;
                        True ↦ MkOctet False True False False True False True False
                      };
                    True ↦
                      match q_4 {
                        False ↦ MkOctet True True False False True False True False;
                        True ↦ MkOctet False False True False True False True False
                      }
                  };
                True ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ MkOctet True False True False True False True False;
                        True ↦ MkOctet False True True False True False True False
                      };
                    True ↦
                      match q_4 {
                        False ↦ MkOctet True True True False True False True False;
                        True ↦ MkOctet False False False True True False True False
                      }
                  }
              };
            True ↦
              match q_2 {
                False ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ MkOctet True False False True True False True False;
                        True ↦ MkOctet False True False True True False True False
                      };
                    True ↦
                      match q_4 {
                        False ↦ MkOctet False True False False True True False False;
                        True ↦ MkOctet True True False False True True False False
                      }
                  };
                True ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ MkOctet False False True False True True False False;
                        True ↦ MkOctet True False True False True True False False
                      };
                    True ↦
                      match q_4 {
                        False ↦ MkOctet False True True False True True False False;
                        True ↦ MkOctet True True True False True True False False
                      }
                  }
              }
          }
      }
  }

fn symbol_of (o : Octet) : Symbol =
  match o {
    MkOctet o0 o1 o2 o3 o4 o5 o6 o7 ↦
      match o7 {
        False ↦
          match o6 {
            False ↦
              match o5 {
                False ↦ SymbolBad;
                True ↦
                  match o4 {
                    False ↦ SymbolBad;
                    True ↦
                      match o3 {
                        False ↦
                          match o2 {
                            False ↦
                              match o1 {
                                False ↦ SymbolBad;
                                True ↦
                                  match o0 {
                                    False ↦ SymbolValue (MkQuintet True True False True False);
                                    True ↦ SymbolValue (MkQuintet True True False True True)
                                  }
                              };
                            True ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ SymbolValue (MkQuintet True True True False False);
                                    True ↦ SymbolValue (MkQuintet True True True False True)
                                  };
                                True ↦
                                  match o0 {
                                    False ↦ SymbolValue (MkQuintet True True True True False);
                                    True ↦ SymbolValue (MkQuintet True True True True True)
                                  }
                              }
                          };
                        True ↦
                          match o2 {
                            False ↦ SymbolBad;
                            True ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ SymbolBad;
                                    True ↦ SymbolPad
                                  };
                                True ↦ SymbolBad
                              }
                          }
                      }
                  }
              };
            True ↦
              match o5 {
                False ↦
                  match o4 {
                    False ↦
                      match o3 {
                        False ↦
                          match o2 {
                            False ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ SymbolBad;
                                    True ↦ SymbolValue (MkQuintet False False False False False)
                                  };
                                True ↦
                                  match o0 {
                                    False ↦
                                      SymbolValue (MkQuintet False False False False True);
                                    True ↦ SymbolValue (MkQuintet False False False True False)
                                  }
                              };
                            True ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ SymbolValue (MkQuintet False False False True True);
                                    True ↦ SymbolValue (MkQuintet False False True False False)
                                  };
                                True ↦
                                  match o0 {
                                    False ↦ SymbolValue (MkQuintet False False True False True);
                                    True ↦ SymbolValue (MkQuintet False False True True False)
                                  }
                              }
                          };
                        True ↦
                          match o2 {
                            False ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ SymbolValue (MkQuintet False False True True True);
                                    True ↦ SymbolValue (MkQuintet False True False False False)
                                  };
                                True ↦
                                  match o0 {
                                    False ↦ SymbolValue (MkQuintet False True False False True);
                                    True ↦ SymbolValue (MkQuintet False True False True False)
                                  }
                              };
                            True ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ SymbolValue (MkQuintet False True False True True);
                                    True ↦ SymbolValue (MkQuintet False True True False False)
                                  };
                                True ↦
                                  match o0 {
                                    False ↦ SymbolValue (MkQuintet False True True False True);
                                    True ↦ SymbolValue (MkQuintet False True True True False)
                                  }
                              }
                          }
                      };
                    True ↦
                      match o3 {
                        False ↦
                          match o2 {
                            False ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ SymbolValue (MkQuintet False True True True True);
                                    True ↦ SymbolValue (MkQuintet True False False False False)
                                  };
                                True ↦
                                  match o0 {
                                    False ↦ SymbolValue (MkQuintet True False False False True);
                                    True ↦ SymbolValue (MkQuintet True False False True False)
                                  }
                              };
                            True ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ SymbolValue (MkQuintet True False False True True);
                                    True ↦ SymbolValue (MkQuintet True False True False False)
                                  };
                                True ↦
                                  match o0 {
                                    False ↦ SymbolValue (MkQuintet True False True False True);
                                    True ↦ SymbolValue (MkQuintet True False True True False)
                                  }
                              }
                          };
                        True ↦
                          match o2 {
                            False ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ SymbolValue (MkQuintet True False True True True);
                                    True ↦ SymbolValue (MkQuintet True True False False False)
                                  };
                                True ↦
                                  match o0 {
                                    False ↦ SymbolValue (MkQuintet True True False False True);
                                    True ↦ SymbolBad
                                  }
                              };
                            True ↦ SymbolBad
                          }
                      }
                  };
                True ↦ SymbolBad
              }
          };
        True ↦ SymbolBad
      }
  }

theorem symbol_of_alphabet
      (q : Quintet)
    : Equal Symbol (symbol_of (alphabet q)) (SymbolValue q) =
  match q {
    MkQuintet q_0 q_1 q_2 q_3 q_4 ↦
      match q_0 {
        False ↦
          match q_1 {
            False ↦
              match q_2 {
                False ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      };
                    True ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      }
                  };
                True ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      };
                    True ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      }
                  }
              };
            True ↦
              match q_2 {
                False ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      };
                    True ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      }
                  };
                True ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      };
                    True ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      }
                  }
              }
          };
        True ↦
          match q_1 {
            False ↦
              match q_2 {
                False ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      };
                    True ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      }
                  };
                True ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      };
                    True ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      }
                  }
              };
            True ↦
              match q_2 {
                False ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      };
                    True ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      }
                  };
                True ↦
                  match q_3 {
                    False ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      };
                    True ↦
                      match q_4 {
                        False ↦ Refl;
                        True ↦ Refl
                      }
                  }
              }
          }
      }
  }

fn spell (o : Octet) (s : Symbol) : Octet =
  match s {
    SymbolValue q ↦ alphabet q;
    SymbolPad ↦ pad_octet;
    SymbolBad ↦ o
  }

theorem symbol_of_spelled (o : Octet) : Equal Octet (spell o (symbol_of o)) (o) =
  match o {
    MkOctet o0 o1 o2 o3 o4 o5 o6 o7 ↦
      match o7 {
        False ↦
          match o6 {
            False ↦
              match o5 {
                False ↦ Refl;
                True ↦
                  match o4 {
                    False ↦ Refl;
                    True ↦
                      match o3 {
                        False ↦
                          match o2 {
                            False ↦
                              match o1 {
                                False ↦ Refl;
                                True ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  }
                              };
                            True ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  };
                                True ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  }
                              }
                          };
                        True ↦
                          match o2 {
                            False ↦ Refl;
                            True ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  };
                                True ↦ Refl
                              }
                          }
                      }
                  }
              };
            True ↦
              match o5 {
                False ↦
                  match o4 {
                    False ↦
                      match o3 {
                        False ↦
                          match o2 {
                            False ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  };
                                True ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  }
                              };
                            True ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  };
                                True ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  }
                              }
                          };
                        True ↦
                          match o2 {
                            False ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  };
                                True ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  }
                              };
                            True ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  };
                                True ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  }
                              }
                          }
                      };
                    True ↦
                      match o3 {
                        False ↦
                          match o2 {
                            False ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  };
                                True ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  }
                              };
                            True ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  };
                                True ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  }
                              }
                          };
                        True ↦
                          match o2 {
                            False ↦
                              match o1 {
                                False ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  };
                                True ↦
                                  match o0 {
                                    False ↦ Refl;
                                    True ↦ Refl
                                  }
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
```

### Transport and strictness proof

The bridge lemmas transport equality through the eight positions and
the remainder. A successful `Some` equality transports a respelling
from the constructed payload to the expected payload. Each short
respelling splits the stored quintets and uses the fill test to fix
exactly the bits that the join discards. Full respelling retains every
bit. The dispatch proof follows the same splits as the group decision:
a refused leaf contradicts acceptance, a padded leaf uses its fill
check, and a full group uses the inverse law on the remaining text.

```ken
theorem group_bridge
      (a0 : Symbol)
      (a1 : Symbol)
      (a2 : Symbol)
      (a3 : Symbol)
      (a4 : Symbol)
      (a5 : Symbol)
      (a6 : Symbol)
      (a7 : Symbol)
      (a8 : Option (List Octet))
      (b0 : Symbol)
      (b1 : Symbol)
      (b2 : Symbol)
      (b3 : Symbol)
      (b4 : Symbol)
      (b5 : Symbol)
      (b6 : Symbol)
      (b7 : Symbol)
      (b8 : Option (List Octet))
      (rest : List Octet)
      (e0 : Equal Symbol (a0) (b0))
      (e1 : Equal Symbol (a1) (b1))
      (e2 : Equal Symbol (a2) (b2))
      (e3 : Equal Symbol (a3) (b3))
      (e4 : Equal Symbol (a4) (b4))
      (e5 : Equal Symbol (a5) (b5))
      (e6 : Equal Symbol (a6) (b6))
      (e7 : Equal Symbol (a7) (b7))
      (e8 : Equal (Option (List Octet)) (a8) (b8))
    : Equal
        (Option (List Octet))
        (decode_group a0 a1 a2 a3 a4 a5 a6 a7 rest a8)
        (decode_group b0 b1 b2 b3 b4 b5 b6 b7 rest b8) =
  J
    (λz _.
      Equal
        (Option (List Octet))
        (decode_group a0 a1 a2 a3 a4 a5 a6 a7 rest a8)
        (decode_group z b1 b2 b3 b4 b5 b6 b7 rest b8))
    (J
      (λz _.
        Equal
          (Option (List Octet))
          (decode_group a0 a1 a2 a3 a4 a5 a6 a7 rest a8)
          (decode_group a0 z b2 b3 b4 b5 b6 b7 rest b8))
      (J
        (λz _.
          Equal
            (Option (List Octet))
            (decode_group a0 a1 a2 a3 a4 a5 a6 a7 rest a8)
            (decode_group a0 a1 z b3 b4 b5 b6 b7 rest b8))
        (J
          (λz _.
            Equal
              (Option (List Octet))
              (decode_group a0 a1 a2 a3 a4 a5 a6 a7 rest a8)
              (decode_group a0 a1 a2 z b4 b5 b6 b7 rest b8))
          (J
            (λz _.
              Equal
                (Option (List Octet))
                (decode_group a0 a1 a2 a3 a4 a5 a6 a7 rest a8)
                (decode_group a0 a1 a2 a3 z b5 b6 b7 rest b8))
            (J
              (λz _.
                Equal
                  (Option (List Octet))
                  (decode_group a0 a1 a2 a3 a4 a5 a6 a7 rest a8)
                  (decode_group a0 a1 a2 a3 a4 z b6 b7 rest b8))
              (J
                (λz _.
                  Equal
                    (Option (List Octet))
                    (decode_group a0 a1 a2 a3 a4 a5 a6 a7 rest a8)
                    (decode_group a0 a1 a2 a3 a4 a5 z b7 rest b8))
                (J
                  (λz _.
                    Equal
                      (Option (List Octet))
                      (decode_group a0 a1 a2 a3 a4 a5 a6 a7 rest a8)
                      (decode_group a0 a1 a2 a3 a4 a5 a6 z rest b8))
                  (J
                    (λz _.
                      Equal
                        (Option (List Octet))
                        (decode_group a0 a1 a2 a3 a4 a5 a6 a7 rest a8)
                        (decode_group a0 a1 a2 a3 a4 a5 a6 a7 rest z))
                    (Refl)
                    e8)
                  e7)
                e6)
              e5)
            e4)
          e3)
        e2)
      e1)
    e0

theorem cells_bridge
      (a0 : Octet)
      (a1 : Octet)
      (a2 : Octet)
      (a3 : Octet)
      (a4 : Octet)
      (a5 : Octet)
      (a6 : Octet)
      (a7 : Octet)
      (a8 : List Octet)
      (b0 : Octet)
      (b1 : Octet)
      (b2 : Octet)
      (b3 : Octet)
      (b4 : Octet)
      (b5 : Octet)
      (b6 : Octet)
      (b7 : Octet)
      (b8 : List Octet)
      (e0 : Equal Octet (a0) (b0))
      (e1 : Equal Octet (a1) (b1))
      (e2 : Equal Octet (a2) (b2))
      (e3 : Equal Octet (a3) (b3))
      (e4 : Equal Octet (a4) (b4))
      (e5 : Equal Octet (a5) (b5))
      (e6 : Equal Octet (a6) (b6))
      (e7 : Equal Octet (a7) (b7))
      (e8 : Equal (List Octet) (a8) (b8))
    : Equal
        (List Octet)
        (cells (a0) (a1) (a2) (a3) (a4) (a5) (a6) (a7) (a8))
        (cells (b0) (b1) (b2) (b3) (b4) (b5) (b6) (b7) (b8)) =
  J
    (λz _.
      Equal
        (List Octet)
        (cells (a0) (a1) (a2) (a3) (a4) (a5) (a6) (a7) (a8))
        (cells (z) (b1) (b2) (b3) (b4) (b5) (b6) (b7) (b8)))
    (J
      (λz _.
        Equal
          (List Octet)
          (cells (a0) (a1) (a2) (a3) (a4) (a5) (a6) (a7) (a8))
          (cells (a0) (z) (b2) (b3) (b4) (b5) (b6) (b7) (b8)))
      (J
        (λz _.
          Equal
            (List Octet)
            (cells (a0) (a1) (a2) (a3) (a4) (a5) (a6) (a7) (a8))
            (cells (a0) (a1) (z) (b3) (b4) (b5) (b6) (b7) (b8)))
        (J
          (λz _.
            Equal
              (List Octet)
              (cells (a0) (a1) (a2) (a3) (a4) (a5) (a6) (a7) (a8))
              (cells (a0) (a1) (a2) (z) (b4) (b5) (b6) (b7) (b8)))
          (J
            (λz _.
              Equal
                (List Octet)
                (cells (a0) (a1) (a2) (a3) (a4) (a5) (a6) (a7) (a8))
                (cells (a0) (a1) (a2) (a3) (z) (b5) (b6) (b7) (b8)))
            (J
              (λz _.
                Equal
                  (List Octet)
                  (cells (a0) (a1) (a2) (a3) (a4) (a5) (a6) (a7) (a8))
                  (cells (a0) (a1) (a2) (a3) (a4) (z) (b6) (b7) (b8)))
              (J
                (λz _.
                  Equal
                    (List Octet)
                    (cells (a0) (a1) (a2) (a3) (a4) (a5) (a6) (a7) (a8))
                    (cells (a0) (a1) (a2) (a3) (a4) (a5) (z) (b7) (b8)))
                (J
                  (λz _.
                    Equal
                      (List Octet)
                      (cells (a0) (a1) (a2) (a3) (a4) (a5) (a6) (a7) (a8))
                      (cells (a0) (a1) (a2) (a3) (a4) (a5) (a6) (z) (b8)))
                  (J
                    (λz _.
                      Equal
                        (List Octet)
                        (cells (a0) (a1) (a2) (a3) (a4) (a5) (a6) (a7) (a8))
                        (cells (a0) (a1) (a2) (a3) (a4) (a5) (a6) (a7) (z)))
                    (Refl)
                    e8)
                  e7)
                e6)
              e5)
            e4)
          e3)
        e2)
      e1)
    e0

theorem respell_bridge
      (rows : List Octet)
      (xs : List Octet)
      (text : List Octet)
      (accepted : Equal
        (Option (List Octet))
        (Some (List Octet) (rows))
        (Some (List Octet) (xs)))
      (h : Equal (List Octet) (base32_encode rows) (text))
    : Equal (List Octet) (base32_encode xs) (text) =
  J
    (λz _. Equal (List Octet) (base32_encode z) (text))
    h
    (cong
      (Option (List Octet))
      (List Octet)
      (Some (List Octet) rows)
      (Some (List Octet) xs)
      payload_or_empty
      accepted)

fn payload_or_empty (decoded : Option (List Octet)) : List Octet =
  match decoded {
    None ↦ Nil Octet;
    Some xs ↦ xs
  }

theorem one_octet_respelled
      (q1 : Quintet) (q2 : Quintet)
    : Equal Bool (low_two_clear q2) (True)
      → Equal
        (List Octet)
        (base32_encode (Cons Octet (join_1 q1 q2) (Nil Octet)))
        (cells
          (alphabet q1)
          (alphabet q2)
          (pad_octet)
          (pad_octet)
          (pad_octet)
          (pad_octet)
          (pad_octet)
          (pad_octet)
          (Nil Octet)) =
  match q1 {
    MkQuintet q1_0 q1_1 q1_2 q1_3 q1_4 ↦
      match q2 {
        MkQuintet q2_0 q2_1 q2_2 q2_3 q2_4 ↦
          match q2_3 {
            False ↦
              match q2_4 {
                False ↦ λok. Refl;
                True ↦ λok. absurd ok
              };
            True ↦ λok. absurd ok
          }
      }
  }

theorem two_octet_respelled
      (q1 : Quintet) (q2 : Quintet) (q3 : Quintet) (q4 : Quintet)
    : Equal Bool (low_four_clear q4) (True)
      → Equal
        (List Octet)
        (base32_encode (Cons Octet (join_1 q1 q2) (Cons Octet (join_2 q2 q3 q4) (Nil Octet))))
        (cells
          (alphabet q1)
          (alphabet q2)
          (alphabet q3)
          (alphabet q4)
          (pad_octet)
          (pad_octet)
          (pad_octet)
          (pad_octet)
          (Nil Octet)) =
  match q1 {
    MkQuintet q1_0 q1_1 q1_2 q1_3 q1_4 ↦
      match q2 {
        MkQuintet q2_0 q2_1 q2_2 q2_3 q2_4 ↦
          match q3 {
            MkQuintet q3_0 q3_1 q3_2 q3_3 q3_4 ↦
              match q4 {
                MkQuintet q4_0 q4_1 q4_2 q4_3 q4_4 ↦
                  match q4_1 {
                    False ↦
                      match q4_2 {
                        False ↦
                          match q4_3 {
                            False ↦
                              match q4_4 {
                                False ↦ λok. Refl;
                                True ↦ λok. absurd ok
                              };
                            True ↦ λok. absurd ok
                          };
                        True ↦ λok. absurd ok
                      };
                    True ↦ λok. absurd ok
                  }
              }
          }
      }
  }

theorem three_octet_respelled
      (q1 : Quintet) (q2 : Quintet) (q3 : Quintet) (q4 : Quintet) (q5 : Quintet)
    : Equal Bool (low_one_clear q5) (True)
      → Equal
        (List Octet)
        (base32_encode
          (Cons
            Octet
            (join_1 q1 q2)
            (Cons Octet (join_2 q2 q3 q4) (Cons Octet (join_3 q4 q5) (Nil Octet)))))
        (cells
          (alphabet q1)
          (alphabet q2)
          (alphabet q3)
          (alphabet q4)
          (alphabet q5)
          (pad_octet)
          (pad_octet)
          (pad_octet)
          (Nil Octet)) =
  match q1 {
    MkQuintet q1_0 q1_1 q1_2 q1_3 q1_4 ↦
      match q2 {
        MkQuintet q2_0 q2_1 q2_2 q2_3 q2_4 ↦
          match q3 {
            MkQuintet q3_0 q3_1 q3_2 q3_3 q3_4 ↦
              match q4 {
                MkQuintet q4_0 q4_1 q4_2 q4_3 q4_4 ↦
                  match q5 {
                    MkQuintet q5_0 q5_1 q5_2 q5_3 q5_4 ↦
                      match q5_4 {
                        False ↦ λok. Refl;
                        True ↦ λok. absurd ok
                      }
                  }
              }
          }
      }
  }

theorem four_octet_respelled
      (q1 : Quintet)
      (q2 : Quintet)
      (q3 : Quintet)
      (q4 : Quintet)
      (q5 : Quintet)
      (q6 : Quintet)
      (q7 : Quintet)
    : Equal Bool (low_three_clear q7) (True)
      → Equal
        (List Octet)
        (base32_encode
          (Cons
            Octet
            (join_1 q1 q2)
            (Cons
              Octet
              (join_2 q2 q3 q4)
              (Cons Octet (join_3 q4 q5) (Cons Octet (join_4 q5 q6 q7) (Nil Octet))))))
        (cells
          (alphabet q1)
          (alphabet q2)
          (alphabet q3)
          (alphabet q4)
          (alphabet q5)
          (alphabet q6)
          (alphabet q7)
          (pad_octet)
          (Nil Octet)) =
  match q1 {
    MkQuintet q1_0 q1_1 q1_2 q1_3 q1_4 ↦
      match q2 {
        MkQuintet q2_0 q2_1 q2_2 q2_3 q2_4 ↦
          match q3 {
            MkQuintet q3_0 q3_1 q3_2 q3_3 q3_4 ↦
              match q4 {
                MkQuintet q4_0 q4_1 q4_2 q4_3 q4_4 ↦
                  match q5 {
                    MkQuintet q5_0 q5_1 q5_2 q5_3 q5_4 ↦
                      match q6 {
                        MkQuintet q6_0 q6_1 q6_2 q6_3 q6_4 ↦
                          match q7 {
                            MkQuintet q7_0 q7_1 q7_2 q7_3 q7_4 ↦
                              match q7_2 {
                                False ↦
                                  match q7_3 {
                                    False ↦
                                      match q7_4 {
                                        False ↦ λok. Refl;
                                        True ↦ λok. absurd ok
                                      };
                                    True ↦ λok. absurd ok
                                  };
                                True ↦ λok. absurd ok
                              }
                          }
                      }
                  }
              }
          }
      }
  }

theorem full_group_respelled
      (q1 : Quintet)
      (q2 : Quintet)
      (q3 : Quintet)
      (q4 : Quintet)
      (q5 : Quintet)
      (q6 : Quintet)
      (q7 : Quintet)
      (q8 : Quintet)
      (ys : List Octet)
    : Equal
        (List Octet)
        (base32_encode
          (Cons
            Octet
            (join_1 q1 q2)
            (Cons
              Octet
              (join_2 q2 q3 q4)
              (Cons
                Octet
                (join_3 q4 q5)
                (Cons Octet (join_4 q5 q6 q7) (Cons Octet (join_5 q7 q8) (ys)))))))
        (cells
          (alphabet q1)
          (alphabet q2)
          (alphabet q3)
          (alphabet q4)
          (alphabet q5)
          (alphabet q6)
          (alphabet q7)
          (alphabet q8)
          (base32_encode ys)) =
  match q1 {
    MkQuintet q1_0 q1_1 q1_2 q1_3 q1_4 ↦
      match q2 {
        MkQuintet q2_0 q2_1 q2_2 q2_3 q2_4 ↦
          match q3 {
            MkQuintet q3_0 q3_1 q3_2 q3_3 q3_4 ↦
              match q4 {
                MkQuintet q4_0 q4_1 q4_2 q4_3 q4_4 ↦
                  match q5 {
                    MkQuintet q5_0 q5_1 q5_2 q5_3 q5_4 ↦
                      match q6 {
                        MkQuintet q6_0 q6_1 q6_2 q6_3 q6_4 ↦
                          match q7 {
                            MkQuintet q7_0 q7_1 q7_2 q7_3 q7_4 ↦
                              match q8 {
                                MkQuintet q8_0 q8_1 q8_2 q8_3 q8_4 ↦ Refl
                              }
                          }
                      }
                  }
              }
          }
      }
  }

theorem one_octet_case
      (q1 : Quintet) (q2 : Quintet) (clear : Bool) (xs : List Octet)
    : Equal Bool (low_two_clear q2) (clear)
      → Equal (Option (List Octet)) (one_octet_tail clear q1 q2) (Some (List Octet) (xs))
      → Equal
        (List Octet)
        (base32_encode xs)
        (cells
          (alphabet q1)
          (alphabet q2)
          (pad_octet)
          (pad_octet)
          (pad_octet)
          (pad_octet)
          (pad_octet)
          (pad_octet)
          (Nil Octet)) =
  match clear {
    False ↦ λok accepted. absurd accepted;
    True ↦
      λok accepted.
        respell_bridge
          (Cons Octet (join_1 q1 q2) (Nil Octet))
          xs
          (cells
            (alphabet q1)
            (alphabet q2)
            (pad_octet)
            (pad_octet)
            (pad_octet)
            (pad_octet)
            (pad_octet)
            (pad_octet)
            (Nil Octet))
          accepted
          (one_octet_respelled q1 q2 ok)
  }

theorem two_octet_case
      (q1 : Quintet)
      (q2 : Quintet)
      (q3 : Quintet)
      (q4 : Quintet)
      (clear : Bool)
      (xs : List Octet)
    : Equal Bool (low_four_clear q4) (clear)
      → Equal (Option (List Octet)) (two_octet_tail clear q1 q2 q3 q4) (Some (List Octet) (xs))
      → Equal
        (List Octet)
        (base32_encode xs)
        (cells
          (alphabet q1)
          (alphabet q2)
          (alphabet q3)
          (alphabet q4)
          (pad_octet)
          (pad_octet)
          (pad_octet)
          (pad_octet)
          (Nil Octet)) =
  match clear {
    False ↦ λok accepted. absurd accepted;
    True ↦
      λok accepted.
        respell_bridge
          (Cons Octet (join_1 q1 q2) (Cons Octet (join_2 q2 q3 q4) (Nil Octet)))
          xs
          (cells
            (alphabet q1)
            (alphabet q2)
            (alphabet q3)
            (alphabet q4)
            (pad_octet)
            (pad_octet)
            (pad_octet)
            (pad_octet)
            (Nil Octet))
          accepted
          (two_octet_respelled q1 q2 q3 q4 ok)
  }

theorem three_octet_case
      (q1 : Quintet)
      (q2 : Quintet)
      (q3 : Quintet)
      (q4 : Quintet)
      (q5 : Quintet)
      (clear : Bool)
      (xs : List Octet)
    : Equal Bool (low_one_clear q5) (clear)
      → Equal
        (Option (List Octet))
        (three_octet_tail clear q1 q2 q3 q4 q5)
        (Some (List Octet) (xs))
      → Equal
        (List Octet)
        (base32_encode xs)
        (cells
          (alphabet q1)
          (alphabet q2)
          (alphabet q3)
          (alphabet q4)
          (alphabet q5)
          (pad_octet)
          (pad_octet)
          (pad_octet)
          (Nil Octet)) =
  match clear {
    False ↦ λok accepted. absurd accepted;
    True ↦
      λok accepted.
        respell_bridge
          (Cons
            Octet
            (join_1 q1 q2)
            (Cons Octet (join_2 q2 q3 q4) (Cons Octet (join_3 q4 q5) (Nil Octet))))
          xs
          (cells
            (alphabet q1)
            (alphabet q2)
            (alphabet q3)
            (alphabet q4)
            (alphabet q5)
            (pad_octet)
            (pad_octet)
            (pad_octet)
            (Nil Octet))
          accepted
          (three_octet_respelled q1 q2 q3 q4 q5 ok)
  }

theorem four_octet_case
      (q1 : Quintet)
      (q2 : Quintet)
      (q3 : Quintet)
      (q4 : Quintet)
      (q5 : Quintet)
      (q6 : Quintet)
      (q7 : Quintet)
      (clear : Bool)
      (xs : List Octet)
    : Equal Bool (low_three_clear q7) (clear)
      → Equal
        (Option (List Octet))
        (four_octet_tail clear q1 q2 q3 q4 q5 q6 q7)
        (Some (List Octet) (xs))
      → Equal
        (List Octet)
        (base32_encode xs)
        (cells
          (alphabet q1)
          (alphabet q2)
          (alphabet q3)
          (alphabet q4)
          (alphabet q5)
          (alphabet q6)
          (alphabet q7)
          (pad_octet)
          (Nil Octet)) =
  match clear {
    False ↦ λok accepted. absurd accepted;
    True ↦
      λok accepted.
        respell_bridge
          (Cons
            Octet
            (join_1 q1 q2)
            (Cons
              Octet
              (join_2 q2 q3 q4)
              (Cons Octet (join_3 q4 q5) (Cons Octet (join_4 q5 q6 q7) (Nil Octet)))))
          xs
          (cells
            (alphabet q1)
            (alphabet q2)
            (alphabet q3)
            (alphabet q4)
            (alphabet q5)
            (alphabet q6)
            (alphabet q7)
            (pad_octet)
            (Nil Octet))
          accepted
          (four_octet_respelled q1 q2 q3 q4 q5 q6 q7 ok)
  }

theorem group_dispatch
      (c1 : Symbol)
      (c2 : Symbol)
      (c3 : Symbol)
      (c4 : Symbol)
      (c5 : Symbol)
      (c6 : Symbol)
      (c7 : Symbol)
      (c8 : Symbol)
      (t1 : Octet)
      (t2 : Octet)
      (t3 : Octet)
      (t4 : Octet)
      (t5 : Octet)
      (t6 : Octet)
      (t7 : Octet)
      (t8 : Octet)
      (rest : List Octet)
      (later : Option (List Octet))
    : ((ys : List Octet)
        → Equal
        (Option (List Octet))
        (later)
        (Some (List Octet) (ys))
        → Equal
        (List Octet)
        (base32_encode ys)
        (rest))
      → (xs : List Octet)
      → Equal
        (Option (List Octet))
        (decode_group c1 c2 c3 c4 c5 c6 c7 c8 rest later)
        (Some (List Octet) (xs))
      → Equal
        (List Octet)
        (base32_encode xs)
        (cells
          (spell t1 c1)
          (spell t2 c2)
          (spell t3 c3)
          (spell t4 c4)
          (spell t5 c5)
          (spell t6 c6)
          (spell t7 c7)
          (spell t8 c8)
          (rest)) =
  match c1 {
    SymbolValue q1 ↦
      match c2 {
        SymbolValue q2 ↦
          match c3 {
            SymbolValue q3 ↦
              match c4 {
                SymbolValue q4 ↦
                  match c5 {
                    SymbolValue q5 ↦
                      match c6 {
                        SymbolValue q6 ↦
                          match c7 {
                            SymbolValue q7 ↦
                              match c8 {
                                SymbolValue q8 ↦
                                  match later {
                                    None ↦ λlater_law xs accepted. absurd accepted;
                                    Some ys ↦
                                      λlater_law xs accepted.
                                        respell_bridge
                                          (Cons
                                            Octet
                                            (join_1 q1 q2)
                                            (Cons
                                              Octet
                                              (join_2 q2 q3 q4)
                                              (Cons
                                                Octet
                                                (join_3 q4 q5)
                                                (Cons
                                                  Octet
                                                  (join_4 q5 q6 q7)
                                                  (Cons Octet (join_5 q7 q8) (ys))))))
                                          xs
                                          (cells
                                            (alphabet q1)
                                            (alphabet q2)
                                            (alphabet q3)
                                            (alphabet q4)
                                            (alphabet q5)
                                            (alphabet q6)
                                            (alphabet q7)
                                            (alphabet q8)
                                            (rest))
                                          accepted
                                          (trans
                                            (List Octet)
                                            (base32_encode
                                              (Cons
                                                Octet
                                                (join_1 q1 q2)
                                                (Cons
                                                  Octet
                                                  (join_2 q2 q3 q4)
                                                  (Cons
                                                    Octet
                                                    (join_3 q4 q5)
                                                    (Cons
                                                      Octet
                                                      (join_4 q5 q6 q7)
                                                      (Cons Octet (join_5 q7 q8) (ys)))))))
                                            (cells
                                              (alphabet q1)
                                              (alphabet q2)
                                              (alphabet q3)
                                              (alphabet q4)
                                              (alphabet q5)
                                              (alphabet q6)
                                              (alphabet q7)
                                              (alphabet q8)
                                              (base32_encode ys))
                                            (cells
                                              (alphabet q1)
                                              (alphabet q2)
                                              (alphabet q3)
                                              (alphabet q4)
                                              (alphabet q5)
                                              (alphabet q6)
                                              (alphabet q7)
                                              (alphabet q8)
                                              (rest))
                                            (full_group_respelled q1 q2 q3 q4 q5 q6 q7 q8 ys)
                                            (cong
                                              (List Octet)
                                              (List Octet)
                                              (base32_encode ys)
                                              rest
                                              (λrest.
                                                cells
                                                  (alphabet q1)
                                                  (alphabet q2)
                                                  (alphabet q3)
                                                  (alphabet q4)
                                                  (alphabet q5)
                                                  (alphabet q6)
                                                  (alphabet q7)
                                                  (alphabet q8)
                                                  (rest))
                                              (later_law ys Refl)))
                                  };
                                SymbolPad ↦
                                  match rest {
                                    Nil ↦
                                      λlater_law xs accepted.
                                        four_octet_case
                                          q1
                                          q2
                                          q3
                                          q4
                                          q5
                                          q6
                                          q7
                                          (low_three_clear q7)
                                          xs
                                          Refl
                                          accepted;
                                    Cons _ _ ↦ λlater_law xs accepted. absurd accepted
                                  };
                                SymbolBad ↦ λlater_law xs accepted. absurd accepted
                              };
                            SymbolPad ↦ λlater_law xs accepted. absurd accepted;
                            SymbolBad ↦ λlater_law xs accepted. absurd accepted
                          };
                        SymbolPad ↦
                          match c7 {
                            SymbolPad ↦
                              match c8 {
                                SymbolPad ↦
                                  match rest {
                                    Nil ↦
                                      λlater_law xs accepted.
                                        three_octet_case
                                          q1
                                          q2
                                          q3
                                          q4
                                          q5
                                          (low_one_clear q5)
                                          xs
                                          Refl
                                          accepted;
                                    Cons _ _ ↦ λlater_law xs accepted. absurd accepted
                                  };
                                SymbolValue _ ↦ λlater_law xs accepted. absurd accepted;
                                SymbolBad ↦ λlater_law xs accepted. absurd accepted
                              };
                            SymbolValue _ ↦ λlater_law xs accepted. absurd accepted;
                            SymbolBad ↦ λlater_law xs accepted. absurd accepted
                          };
                        SymbolBad ↦ λlater_law xs accepted. absurd accepted
                      };
                    SymbolPad ↦
                      match c6 {
                        SymbolPad ↦
                          match c7 {
                            SymbolPad ↦
                              match c8 {
                                SymbolPad ↦
                                  match rest {
                                    Nil ↦
                                      λlater_law xs accepted.
                                        two_octet_case
                                          q1
                                          q2
                                          q3
                                          q4
                                          (low_four_clear q4)
                                          xs
                                          Refl
                                          accepted;
                                    Cons _ _ ↦ λlater_law xs accepted. absurd accepted
                                  };
                                SymbolValue _ ↦ λlater_law xs accepted. absurd accepted;
                                SymbolBad ↦ λlater_law xs accepted. absurd accepted
                              };
                            SymbolValue _ ↦ λlater_law xs accepted. absurd accepted;
                            SymbolBad ↦ λlater_law xs accepted. absurd accepted
                          };
                        SymbolValue _ ↦ λlater_law xs accepted. absurd accepted;
                        SymbolBad ↦ λlater_law xs accepted. absurd accepted
                      };
                    SymbolBad ↦ λlater_law xs accepted. absurd accepted
                  };
                SymbolPad ↦ λlater_law xs accepted. absurd accepted;
                SymbolBad ↦ λlater_law xs accepted. absurd accepted
              };
            SymbolPad ↦
              match c4 {
                SymbolPad ↦
                  match c5 {
                    SymbolPad ↦
                      match c6 {
                        SymbolPad ↦
                          match c7 {
                            SymbolPad ↦
                              match c8 {
                                SymbolPad ↦
                                  match rest {
                                    Nil ↦
                                      λlater_law xs accepted.
                                        one_octet_case
                                          q1
                                          q2
                                          (low_two_clear q2)
                                          xs
                                          Refl
                                          accepted;
                                    Cons _ _ ↦ λlater_law xs accepted. absurd accepted
                                  };
                                SymbolValue _ ↦ λlater_law xs accepted. absurd accepted;
                                SymbolBad ↦ λlater_law xs accepted. absurd accepted
                              };
                            SymbolValue _ ↦ λlater_law xs accepted. absurd accepted;
                            SymbolBad ↦ λlater_law xs accepted. absurd accepted
                          };
                        SymbolValue _ ↦ λlater_law xs accepted. absurd accepted;
                        SymbolBad ↦ λlater_law xs accepted. absurd accepted
                      };
                    SymbolValue _ ↦ λlater_law xs accepted. absurd accepted;
                    SymbolBad ↦ λlater_law xs accepted. absurd accepted
                  };
                SymbolValue _ ↦ λlater_law xs accepted. absurd accepted;
                SymbolBad ↦ λlater_law xs accepted. absurd accepted
              };
            SymbolBad ↦ λlater_law xs accepted. absurd accepted
          };
        SymbolPad ↦ λlater_law xs accepted. absurd accepted;
        SymbolBad ↦ λlater_law xs accepted. absurd accepted
      };
    SymbolPad ↦ λlater_law xs accepted. absurd accepted;
    SymbolBad ↦ λlater_law xs accepted. absurd accepted
  }

theorem decoded_text_respelled
      (xs : List Octet)
    : (rows : List Octet)
      → Equal (Option (List Octet)) (base32_decode xs) (Some (List Octet) (rows))
      → Equal (List Octet) (base32_encode rows) (xs) =
  match xs {
    Nil ↦ λxs accepted. respell_bridge (Nil Octet) xs (Nil Octet) accepted Proved;
    Cons t1 after_t1 ↦
      match after_t1 {
        Nil ↦ λxs accepted. absurd accepted;
        Cons t2 after_t2 ↦
          match after_t2 {
            Nil ↦ λxs accepted. absurd accepted;
            Cons t3 after_t3 ↦
              match after_t3 {
                Nil ↦ λxs accepted. absurd accepted;
                Cons t4 after_t4 ↦
                  match after_t4 {
                    Nil ↦ λxs accepted. absurd accepted;
                    Cons t5 after_t5 ↦
                      match after_t5 {
                        Nil ↦ λxs accepted. absurd accepted;
                        Cons t6 after_t6 ↦
                          match after_t6 {
                            Nil ↦ λxs accepted. absurd accepted;
                            Cons t7 after_t7 ↦
                              match after_t7 {
                                Nil ↦ λxs accepted. absurd accepted;
                                Cons t8 after_t8 ↦
                                  λxs accepted.
                                    trans
                                      (List Octet)
                                      (base32_encode xs)
                                      (cells
                                        (spell t1 (symbol_of t1))
                                        (spell t2 (symbol_of t2))
                                        (spell t3 (symbol_of t3))
                                        (spell t4 (symbol_of t4))
                                        (spell t5 (symbol_of t5))
                                        (spell t6 (symbol_of t6))
                                        (spell t7 (symbol_of t7))
                                        (spell t8 (symbol_of t8))
                                        (after_t8))
                                      (cells (t1) (t2) (t3) (t4) (t5) (t6) (t7) (t8) (after_t8))
                                      (group_dispatch
                                        (symbol_of t1)
                                        (symbol_of t2)
                                        (symbol_of t3)
                                        (symbol_of t4)
                                        (symbol_of t5)
                                        (symbol_of t6)
                                        (symbol_of t7)
                                        (symbol_of t8)
                                        t1
                                        t2
                                        t3
                                        t4
                                        t5
                                        t6
                                        t7
                                        t8
                                        after_t8
                                        (base32_decode after_t8)
                                        (λys h. decoded_text_respelled after_t8 ys h)
                                        xs
                                        accepted)
                                      (cells_bridge
                                        (spell t1 (symbol_of t1))
                                        (spell t2 (symbol_of t2))
                                        (spell t3 (symbol_of t3))
                                        (spell t4 (symbol_of t4))
                                        (spell t5 (symbol_of t5))
                                        (spell t6 (symbol_of t6))
                                        (spell t7 (symbol_of t7))
                                        (spell t8 (symbol_of t8))
                                        after_t8
                                        t1
                                        t2
                                        t3
                                        t4
                                        t5
                                        t6
                                        t7
                                        t8
                                        after_t8
                                        (symbol_of_spelled t1)
                                        (symbol_of_spelled t2)
                                        (symbol_of_spelled t3)
                                        (symbol_of_spelled t4)
                                        (symbol_of_spelled t5)
                                        (symbol_of_spelled t6)
                                        (symbol_of_spelled t7)
                                        (symbol_of_spelled t8)
                                        Refl)
                              }
                          }
                      }
                  }
              }
          }
      }
  }
```

## 3. Using it

The octets for `foob` encode to `MZXW6YQ=`. Decoding that spelling
returns `Some` of the four original octets. `MZXW6YR=` differs only in
a fill bit and is refused. Empty text succeeds with an empty payload,
which is distinct from refusal.

## 4. Laws & proofs

The checked exports above are `base32_decode_encode`,
`base32_encode_length`, and `base32_encode_decode`. In particular the
last law lets a client re-emit any accepted spelling exactly, even when
the text contains several full groups and a short final group.

## 5. Design notes

The padding decision is structural, not a lookup table. Its shape
distinguishes non-alphabet symbols, misplaced pad, trailing text and
nonzero fill without inferring a shape from the count of `=` bytes.
There is no common group codec with Base64: Base32 needs different
cuts, joins, and accepted leaves.

## 6. References

- [§73.6, Base32 over octets][spec] is the operation and law contract.
- RFC 4648 §6 names the alphabet and §10 names the worked vectors.

## 7. Trust & derivation

The package adds no axioms or primitives. It uses structural cases,
recursion, and existing equality transport; the length proof computes
with `length` from `Data.Collections.List` and `mul` from
`Data.Numeric.Nat.Arithmetic`. Bit wiring and admissible shapes come
from the settled §73.6 design; worked observations were checked against
GNU coreutils 9.7 binary output only.

[spec]: ../../../../spec/50-stdlib/73-protocol-encoding.md#6-base32-over-octets
