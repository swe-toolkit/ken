# Base64 encoding

`base64_encode` writes a list of octets as standard Base64 text, and
`base64_decode` reads such text back, refusing every spelling that is not
the canonical encoding of some payload. Three checked laws say that
decoding recovers every encoded payload, that the text is four octets per
started group of three, and that a successful decode re-encodes to exactly
the text it read.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

Base64 carries arbitrary octets through channels that only accept a small
set of printable characters: mail bodies, configuration files, URLs after
one more substitution, and terminals. Each group of three payload octets
becomes four characters drawn from a 64-symbol alphabet, and a short final
group is padded with `=` so that the text length is always a multiple of
four. The `base64` command-line tool is the intended client: it reads and
writes text, while this package supplies the codec underneath.

The package is strict in the sense of RFC 4648. A decoder that skipped
unknown characters, accepted missing padding or ignored the unused bits of
a padded group would map several spellings to one payload. That is
convenient for a lenient reader but wrong for anything that compares or
hashes encoded text, and it hides corruption. Here the decoder accepts
exactly the texts the encoder can produce. Lenient behaviour, such as
stripping line breaks, belongs to the client, which can normalize its
input and then call the strict decoder.

Both directions work on `List Octet`, the octet type of
`Protocol.Encoding.Varint`. The encoded text is a list of ASCII code
values, not a `String`, so a client can write it to a byte stream without
a character conversion.

## 2. Definition

The package imports `cong` and `trans` for its proofs, `length` and `mul`
for the length law, and the octet type with its checked equality from
Varint.

```ken
import Core.Logic.Transport (cong, trans)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (mul)

import Protocol.Encoding.Varint (Octet, MkOctet, octet_eq, octet_eq_sound)
```

### Encoding and decoding

`base64_encode` takes the payload three octets at a time. A full group
becomes four alphabet octets. A final group of one octet becomes two
alphabet octets and `==`; a final group of two becomes three alphabet
octets and `=`. Empty input gives empty text. The bit groups are cut by
the private steps under
[Splitting and joining bit groups](#splitting-and-joining-bit-groups), and
the zero fill of a short group comes from splitting it against
`zero_octet`.

```ken
pub fn base64_encode (bytes : List Octet) : List Octet =
  match bytes {
    Nil ↦ Nil Octet;
    Cons a after_a ↦
      match after_a {
        Nil ↦
          Cons Octet (alphabet (sextet_first a))
          (Cons Octet (alphabet (sextet_second a zero_octet))
          (Cons Octet pad_octet
          (Cons Octet pad_octet
          (Nil Octet))));
        Cons b after_b ↦
          match after_b {
            Nil ↦
              Cons Octet (alphabet (sextet_first a))
              (Cons Octet (alphabet (sextet_second a b))
              (Cons Octet (alphabet (sextet_third b zero_octet))
              (Cons Octet pad_octet
              (Nil Octet))));
            Cons c rest ↦
              Cons Octet (alphabet (sextet_first a))
              (Cons Octet (alphabet (sextet_second a b))
              (Cons Octet (alphabet (sextet_third b c))
              (Cons Octet (alphabet (sextet_fourth c))
              (base64_encode rest))))
          }
      }
  }
```

`base64_decode` reads the text four octets at a time. Empty text decodes
to `Some` of the empty payload, and a text whose length is not a multiple
of four is refused. Each group of four is classified symbol by symbol with
`symbol_of` and judged by `decode_group`, which is described under
[Strict groups](#strict-groups). The decoding of the remaining text is
passed to `decode_group`, which keeps it only after a full group.

```ken
pub fn base64_decode (text : List Octet) : Option (List Octet) =
  match text {
    Nil ↦ Some (List Octet) (Nil Octet);
    Cons t1 after_1 ↦
      match after_1 {
        Nil ↦ None (List Octet);
        Cons t2 after_2 ↦
          match after_2 {
            Nil ↦ None (List Octet);
            Cons t3 after_3 ↦
              match after_3 {
                Nil ↦ None (List Octet);
                Cons t4 rest ↦
                  decode_group
                    (symbol_of t1)
                    (symbol_of t2)
                    (symbol_of t3)
                    (symbol_of t4)
                    rest
                    (base64_decode rest)
              }
          }
      }
  }
```

`base64_quanta n` is the number of groups, full or short, in a payload of
`n` octets: the ceiling of `n` divided by three, by structural recursion
rather than division.

```ken
pub fn base64_quanta (n : Nat) : Nat =
  match n {
    Zero ↦ Zero;
    Suc after_one ↦
      match after_one {
        Zero ↦ Suc Zero;
        Suc after_two ↦
          match after_two {
            Zero ↦ Suc Zero;
            Suc m ↦ Suc (base64_quanta m)
          }
      }
  }
```

### The laws

`base64_decode_encode` says that decoding the encoding of any payload
gives the payload back.

```ken
pub theorem base64_decode_encode
      (xs : List Octet)
    : Equal (Option (List Octet)) (base64_decode (base64_encode xs)) (Some (List Octet) xs) =
  match xs {
    Nil ↦ Proved;
    Cons a after_a ↦
      match after_a {
        Nil ↦
          match a {
            MkOctet a0 a1 a2 a3 a4 a5 a6 a7 ↦
              let
                octet_a = MkOctet a0 a1 a2 a3 a4 a5 a6 a7;
                first = sextet_first octet_a;
                second = sextet_second octet_a zero_octet
              in
                decode_group_bridge
                  (symbol_of (alphabet first))
                  (SymbolValue first)
                  (symbol_of (alphabet second))
                  (SymbolValue second)
                  (symbol_of pad_octet)
                  SymbolPad
                  (symbol_of pad_octet)
                  SymbolPad
                  (Nil Octet)
                  (base64_decode (Nil Octet))
                  (Some (List Octet) (Nil Octet))
                  (symbol_of_alphabet first)
                  (symbol_of_alphabet second)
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
                        first = sextet_first octet_a;
                        second = sextet_second octet_a octet_b;
                        third = sextet_third octet_b zero_octet
                      in
                        decode_group_bridge
                          (symbol_of (alphabet first))
                          (SymbolValue first)
                          (symbol_of (alphabet second))
                          (SymbolValue second)
                          (symbol_of (alphabet third))
                          (SymbolValue third)
                          (symbol_of pad_octet)
                          SymbolPad
                          (Nil Octet)
                          (base64_decode (Nil Octet))
                          (Some (List Octet) (Nil Octet))
                          (symbol_of_alphabet first)
                          (symbol_of_alphabet second)
                          (symbol_of_alphabet third)
                          Proved
                          Proved
                  }
              };
            Cons c rest ↦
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
                            first = sextet_first octet_a;
                            second = sextet_second octet_a octet_b;
                            third = sextet_third octet_b octet_c;
                            fourth = sextet_fourth octet_c
                          in
                            decode_group_bridge
                              (symbol_of (alphabet first))
                              (SymbolValue first)
                              (symbol_of (alphabet second))
                              (SymbolValue second)
                              (symbol_of (alphabet third))
                              (SymbolValue third)
                              (symbol_of (alphabet fourth))
                              (SymbolValue fourth)
                              (base64_encode rest)
                              (base64_decode (base64_encode rest))
                              (Some (List Octet) rest)
                              (symbol_of_alphabet first)
                              (symbol_of_alphabet second)
                              (symbol_of_alphabet third)
                              (symbol_of_alphabet fourth)
                              (base64_decode_encode rest)
                      }
                  }
              }
          }
      }
  }
```

`base64_encode_length` gives the length of the encoded text, padding
included: four octets for every group.

```ken
pub theorem base64_encode_length
      (xs : List Octet)
    : Equal Nat
        (length Octet (base64_encode xs))
        (mul (Suc (Suc (Suc (Suc Zero)))) (base64_quanta (length Octet xs))) =
  match xs {
    Nil ↦ Proved;
    Cons a after_a ↦
      match after_a {
        Nil ↦ Proved;
        Cons b after_b ↦
          match after_b {
            Nil ↦ Proved;
            Cons c rest ↦
              cong
                Nat
                Nat
                (length Octet (base64_encode rest))
                (mul (Suc (Suc (Suc (Suc Zero)))) (base64_quanta (length Octet rest)))
                (λn. Suc (Suc (Suc (Suc n))))
                (base64_encode_length rest)
          }
      }
  }
```

`base64_encode_decode` is the strictness law. If `base64_decode` accepts a
text, re-encoding the payload reproduces the whole text. No accepted text
carries a non-alphabet octet, misplaced padding, nonzero fill bits or
trailing octets after a padded group, because the encoder never writes
one.

```ken
pub theorem base64_encode_decode
      (text : List Octet)
      (xs : List Octet)
      (h : Equal (Option (List Octet)) (base64_decode text) (Some (List Octet) xs))
    : Equal (List Octet) (base64_encode xs) text =
  decoded_text_respelled text xs h
```

### Sextets and symbols

A `Sextet` is six `Bool` fields, written from the most significant bit
`v5` to the least significant `v0`, so that a constructor reads like the
binary value of the symbol. A `Symbol` is what one octet of text means to
the decoder: an alphabet symbol with its six-bit value, the padding octet,
or anything else.

```ken
data Sextet : Type where {
  MkSextet :
    (v5 : Bool) → (v4 : Bool) → (v3 : Bool) → (v2 : Bool) → (v1 : Bool) → (v0 : Bool) → Sextet
}

data Symbol : Type where {
  SymbolValue : (value : Sextet) → Symbol;
  SymbolPad : Symbol;
  SymbolBad : Symbol
}
```

`zero_octet` supplies the zero fill of a short final group. `pad_octet` is
the padding octet `=`, `0x3D`, which is not in the alphabet.

```ken
const zero_octet : Octet = MkOctet False False False False False False False False

const pad_octet : Octet = MkOctet True False True True True True False False
```

### Splitting and joining bit groups

An `Octet` lists its bits from `bit0`, the least significant, to `bit7`.
The encoder reads three octets from `bit7` down to `bit0` and cuts the 24
bits into four sextets: the top six bits of the first octet, its low two
bits with the top four of the second, the low four of the second with the
top two of the third, and the low six of the third. Each `sextet_` step
cuts one of these groups. A short group passes `zero_octet` as its missing
neighbour, which supplies the zero fill.

```ken
fn sextet_first (a : Octet) : Sextet =
  match a {
    MkOctet a0 a1 a2 a3 a4 a5 a6 a7 ↦ MkSextet a7 a6 a5 a4 a3 a2
  }

fn sextet_second (a : Octet) (b : Octet) : Sextet =
  match a {
    MkOctet a0 a1 _ _ _ _ _ _ ↦
      match b {
        MkOctet _ _ _ _ b4 b5 b6 b7 ↦ MkSextet a1 a0 b7 b6 b5 b4
      }
  }

fn sextet_third (b : Octet) (c : Octet) : Sextet =
  match b {
    MkOctet b0 b1 b2 b3 _ _ _ _ ↦
      match c {
        MkOctet _ _ _ _ _ _ c6 c7 ↦ MkSextet b3 b2 b1 b0 c7 c6
      }
  }

fn sextet_fourth (c : Octet) : Sextet =
  match c {
    MkOctet c0 c1 c2 c3 c4 c5 _ _ ↦ MkSextet c5 c4 c3 c2 c1 c0
  }
```

The decoder joins sextets back into octets in the same bit order. Each
`join_` step reads the bits of one payload octet out of the two sextets
that share them.

```ken
fn join_first (s1 : Sextet) (s2 : Sextet) : Octet =
  match s1 {
    MkSextet p5 p4 p3 p2 p1 p0 ↦
      match s2 {
        MkSextet q5 q4 _ _ _ _ ↦ MkOctet q4 q5 p0 p1 p2 p3 p4 p5
      }
  }

fn join_second (s2 : Sextet) (s3 : Sextet) : Octet =
  match s2 {
    MkSextet _ _ q3 q2 q1 q0 ↦
      match s3 {
        MkSextet r5 r4 r3 r2 _ _ ↦ MkOctet r2 r3 r4 r5 q0 q1 q2 q3
      }
  }

fn join_third (s3 : Sextet) (s4 : Sextet) : Octet =
  match s3 {
    MkSextet _ _ _ _ r1 r0 ↦
      match s4 {
        MkSextet u5 u4 u3 u2 u1 u0 ↦ MkOctet u0 u1 u2 u3 u4 u5 r0 r1
      }
  }
```

### The alphabet

`alphabet` maps a sextet to its symbol in the standard alphabet
`ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/`, where
a symbol's zero-based position is its six-bit value. The table is a
complete case split on the six bits, so each of the 64 entries can be
checked by eye against the ASCII code of its symbol.

```ken
fn alphabet (s : Sextet) : Octet =
  match s {
    MkSextet v5 v4 v3 v2 v1 v0 ↦
      match v5 {
        False ↦
          match v4 {
            False ↦
              match v3 {
                False ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet True False False False False False True False;
                            True ↦ MkOctet False True False False False False True False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet True True False False False False True False;
                            True ↦ MkOctet False False True False False False True False
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet True False True False False False True False;
                            True ↦ MkOctet False True True False False False True False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet True True True False False False True False;
                            True ↦ MkOctet False False False True False False True False
                          }
                      }
                  };
                True ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet True False False True False False True False;
                            True ↦ MkOctet False True False True False False True False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet True True False True False False True False;
                            True ↦ MkOctet False False True True False False True False
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet True False True True False False True False;
                            True ↦ MkOctet False True True True False False True False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet True True True True False False True False;
                            True ↦ MkOctet False False False False True False True False
                          }
                      }
                  }
              };
            True ↦
              match v3 {
                False ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet True False False False True False True False;
                            True ↦ MkOctet False True False False True False True False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet True True False False True False True False;
                            True ↦ MkOctet False False True False True False True False
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet True False True False True False True False;
                            True ↦ MkOctet False True True False True False True False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet True True True False True False True False;
                            True ↦ MkOctet False False False True True False True False
                          }
                      }
                  };
                True ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet True False False True True False True False;
                            True ↦ MkOctet False True False True True False True False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet True False False False False True True False;
                            True ↦ MkOctet False True False False False True True False
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet True True False False False True True False;
                            True ↦ MkOctet False False True False False True True False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet True False True False False True True False;
                            True ↦ MkOctet False True True False False True True False
                          }
                      }
                  }
              }
          };
        True ↦
          match v4 {
            False ↦
              match v3 {
                False ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet True True True False False True True False;
                            True ↦ MkOctet False False False True False True True False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet True False False True False True True False;
                            True ↦ MkOctet False True False True False True True False
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet True True False True False True True False;
                            True ↦ MkOctet False False True True False True True False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet True False True True False True True False;
                            True ↦ MkOctet False True True True False True True False
                          }
                      }
                  };
                True ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet True True True True False True True False;
                            True ↦ MkOctet False False False False True True True False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet True False False False True True True False;
                            True ↦ MkOctet False True False False True True True False
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet True True False False True True True False;
                            True ↦ MkOctet False False True False True True True False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet True False True False True True True False;
                            True ↦ MkOctet False True True False True True True False
                          }
                      }
                  }
              };
            True ↦
              match v3 {
                False ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet True True True False True True True False;
                            True ↦ MkOctet False False False True True True True False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet True False False True True True True False;
                            True ↦ MkOctet False True False True True True True False
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet False False False False True True False False;
                            True ↦ MkOctet True False False False True True False False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet False True False False True True False False;
                            True ↦ MkOctet True True False False True True False False
                          }
                      }
                  };
                True ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet False False True False True True False False;
                            True ↦ MkOctet True False True False True True False False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet False True True False True True False False;
                            True ↦ MkOctet True True True False True True False False
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ MkOctet False False False True True True False False;
                            True ↦ MkOctet True False False True True True False False
                          };
                        True ↦
                          match v0 {
                            False ↦ MkOctet True True False True False True False False;
                            True ↦ MkOctet True True True True False True False False
                          }
                      }
                  }
              }
          }
      }
  }
```

`symbol_of` classifies one octet of text. It splits on the octet's bits
from `bit7` down and stops as soon as the bits seen so far rule out every
alphabet symbol and the padding octet, so most non-alphabet octets are
refused after a few bits.

```ken
fn symbol_of (t : Octet) : Symbol =
  match t {
    MkOctet b0 b1 b2 b3 b4 b5 b6 b7 ↦
      match b7 {
        False ↦
          match b6 {
            False ↦
              match b5 {
                False ↦ SymbolBad;
                True ↦
                  match b4 {
                    False ↦
                      match b3 {
                        False ↦ SymbolBad;
                        True ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦ SymbolBad;
                                True ↦
                                  match b0 {
                                    False ↦ SymbolBad;
                                    True ↦ SymbolValue (MkSextet True True True True True False)
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦ SymbolBad;
                                True ↦
                                  match b0 {
                                    False ↦ SymbolBad;
                                    True ↦ SymbolValue (MkSextet True True True True True True)
                                  }
                              }
                          }
                      };
                    True ↦
                      match b3 {
                        False ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet True True False True False False);
                                    True ↦
                                      SymbolValue (MkSextet True True False True False True)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet True True False True True False);
                                    True ↦ SymbolValue (MkSextet True True False True True True)
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet True True True False False False);
                                    True ↦
                                      SymbolValue (MkSextet True True True False False True)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet True True True False True False);
                                    True ↦ SymbolValue (MkSextet True True True False True True)
                                  }
                              }
                          };
                        True ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet True True True True False False);
                                    True ↦ SymbolValue (MkSextet True True True True False True)
                                  };
                                True ↦ SymbolBad
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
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
              match b5 {
                False ↦
                  match b4 {
                    False ↦
                      match b3 {
                        False ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ SymbolBad;
                                    True ↦
                                      SymbolValue (MkSextet False False False False False False)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False False False False False True);
                                    True ↦
                                      SymbolValue (MkSextet False False False False True False)
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False False False False True True);
                                    True ↦
                                      SymbolValue (MkSextet False False False True False False)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False False False True False True);
                                    True ↦
                                      SymbolValue (MkSextet False False False True True False)
                                  }
                              }
                          };
                        True ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False False False True True True);
                                    True ↦
                                      SymbolValue (MkSextet False False True False False False)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False False True False False True);
                                    True ↦
                                      SymbolValue (MkSextet False False True False True False)
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False False True False True True);
                                    True ↦
                                      SymbolValue (MkSextet False False True True False False)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False False True True False True);
                                    True ↦
                                      SymbolValue (MkSextet False False True True True False)
                                  }
                              }
                          }
                      };
                    True ↦
                      match b3 {
                        False ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False False True True True True);
                                    True ↦
                                      SymbolValue (MkSextet False True False False False False)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False True False False False True);
                                    True ↦
                                      SymbolValue (MkSextet False True False False True False)
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False True False False True True);
                                    True ↦
                                      SymbolValue (MkSextet False True False True False False)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False True False True False True);
                                    True ↦
                                      SymbolValue (MkSextet False True False True True False)
                                  }
                              }
                          };
                        True ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False True False True True True);
                                    True ↦
                                      SymbolValue (MkSextet False True True False False False)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False True True False False True);
                                    True ↦ SymbolBad
                                  }
                              };
                            True ↦ SymbolBad
                          }
                      }
                  };
                True ↦
                  match b4 {
                    False ↦
                      match b3 {
                        False ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ SymbolBad;
                                    True ↦
                                      SymbolValue (MkSextet False True True False True False)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False True True False True True);
                                    True ↦
                                      SymbolValue (MkSextet False True True True False False)
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False True True True False True);
                                    True ↦
                                      SymbolValue (MkSextet False True True True True False)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet False True True True True True);
                                    True ↦
                                      SymbolValue (MkSextet True False False False False False)
                                  }
                              }
                          };
                        True ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet True False False False False True);
                                    True ↦
                                      SymbolValue (MkSextet True False False False True False)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet True False False False True True);
                                    True ↦
                                      SymbolValue (MkSextet True False False True False False)
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet True False False True False True);
                                    True ↦
                                      SymbolValue (MkSextet True False False True True False)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet True False False True True True);
                                    True ↦
                                      SymbolValue (MkSextet True False True False False False)
                                  }
                              }
                          }
                      };
                    True ↦
                      match b3 {
                        False ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet True False True False False True);
                                    True ↦
                                      SymbolValue (MkSextet True False True False True False)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet True False True False True True);
                                    True ↦
                                      SymbolValue (MkSextet True False True True False False)
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet True False True True False True);
                                    True ↦
                                      SymbolValue (MkSextet True False True True True False)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet True False True True True True);
                                    True ↦
                                      SymbolValue (MkSextet True True False False False False)
                                  }
                              }
                          };
                        True ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet True True False False False True);
                                    True ↦
                                      SymbolValue (MkSextet True True False False True False)
                                  };
                                True ↦
                                  match b0 {
                                    False ↦
                                      SymbolValue (MkSextet True True False False True True);
                                    True ↦ SymbolBad
                                  }
                              };
                            True ↦ SymbolBad
                          }
                      }
                  }
              }
          };
        True ↦ SymbolBad
      }
  }
```

### Strict groups

`decode_group` judges one group of four text octets from their symbols.
Four alphabet symbols are a full group, which yields three payload
octets followed by the decoding of the remaining text. A group padded as
`xx==` or `xxx=` is accepted only as the last group of the text and only
when its fill bits are zero. Every other combination, including padding
in the first two positions, is refused.

```ken
fn decode_group
      (c1 : Symbol)
      (c2 : Symbol)
      (c3 : Symbol)
      (c4 : Symbol)
      (rest : List Octet)
      (later : Option (List Octet))
    : Option (List Octet) =
  match c1 {
    SymbolValue s1 ↦
      match c2 {
        SymbolValue s2 ↦
          match c3 {
            SymbolValue s3 ↦
              match c4 {
                SymbolValue s4 ↦ full_group s1 s2 s3 s4 later;
                SymbolPad ↦
                  match rest {
                    Nil ↦ two_octet_tail (low_two_clear s3) s1 s2 s3;
                    Cons _ _ ↦ None (List Octet)
                  };
                SymbolBad ↦ None (List Octet)
              };
            SymbolPad ↦
              match c4 {
                SymbolValue _ ↦ None (List Octet);
                SymbolPad ↦
                  match rest {
                    Nil ↦ one_octet_tail (low_four_clear s2) s1 s2;
                    Cons _ _ ↦ None (List Octet)
                  };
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
      (s1 : Sextet) (s2 : Sextet) (s3 : Sextet) (s4 : Sextet) (later : Option (List Octet))
    : Option (List Octet) =
  match later {
    None ↦ None (List Octet);
    Some ys ↦
      Some
        (List Octet)
        (Cons Octet (join_first s1 s2)
        (Cons Octet (join_second s2 s3)
        (Cons Octet (join_third s3 s4)
        ys)))
  }
```

A one-octet final group keeps only the top two bits of its second
sextet, so the low four must be zero. A two-octet final group keeps the
top four bits of its third sextet, so the low two must be zero. The two
fill checks are separate functions, and `decode_group` passes their
answers to the tail steps.

```ken
fn low_four_clear (s : Sextet) : Bool =
  match s {
    MkSextet _ _ v3 v2 v1 v0 ↦
      match v3 {
        True ↦ False;
        False ↦
          match v2 {
            True ↦ False;
            False ↦
              match v1 {
                True ↦ False;
                False ↦
                  match v0 {
                    True ↦ False;
                    False ↦ True
                  }
              }
          }
      }
  }

fn low_two_clear (s : Sextet) : Bool =
  match s {
    MkSextet _ _ _ _ v1 v0 ↦
      match v1 {
        True ↦ False;
        False ↦
          match v0 {
            True ↦ False;
            False ↦ True
          }
      }
  }

fn one_octet_tail (clear : Bool) (s1 : Sextet) (s2 : Sextet) : Option (List Octet) =
  match clear {
    True ↦ Some (List Octet) (Cons Octet (join_first s1 s2) (Nil Octet));
    False ↦ None (List Octet)
  }

fn two_octet_tail
      (clear : Bool) (s1 : Sextet) (s2 : Sextet) (s3 : Sextet)
    : Option (List Octet) =
  match clear {
    True ↦
      Some
        (List Octet)
        (Cons Octet (join_first s1 s2) (Cons Octet (join_second s2 s3) (Nil Octet)));
    False ↦ None (List Octet)
  }
```

### Proof steps

The laws reach the alphabet only through two lemmas about single
symbols. `symbol_of_alphabet` says that `symbol_of` reads every alphabet
symbol back as its own sextet; the proof is the same 64-way split as the
table, and every leaf closes by computation.

```ken
theorem symbol_of_alphabet
      (s : Sextet)
    : Equal Symbol (symbol_of (alphabet s)) (SymbolValue s) =
  match s {
    MkSextet v5 v4 v3 v2 v1 v0 ↦
      match v5 {
        False ↦
          match v4 {
            False ↦
              match v3 {
                False ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      }
                  };
                True ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      }
                  }
              };
            True ↦
              match v3 {
                False ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      }
                  };
                True ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      }
                  }
              }
          };
        True ↦
          match v4 {
            False ↦
              match v3 {
                False ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      }
                  };
                True ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      }
                  }
              };
            True ↦
              match v3 {
                False ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      }
                  };
                True ↦
                  match v2 {
                    False ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      };
                    True ↦
                      match v1 {
                        False ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          };
                        True ↦
                          match v0 {
                            False ↦ Refl;
                            True ↦ Refl
                          }
                      }
                  }
              }
          }
      }
  }
```

`symbol_spelled t c` says that the text octet `t` really spells the
symbol `c`: an alphabet symbol must be spelled by its alphabet octet and
padding by `pad_octet`, while a refused octet spells nothing.
`symbol_of_spelled` proves that `symbol_of` only ever answers with a
symbol that its input spells. The proof follows the decision tree of
`symbol_of`, and every leaf closes by computation.

```ken
fn symbol_spelled (t : Octet) (c : Symbol) : Bool =
  match c {
    SymbolValue s ↦ octet_eq (alphabet s) t;
    SymbolPad ↦ octet_eq pad_octet t;
    SymbolBad ↦ True
  }

theorem symbol_of_spelled (t : Octet) : Equal Bool (symbol_spelled t (symbol_of t)) True =
  match t {
    MkOctet b0 b1 b2 b3 b4 b5 b6 b7 ↦
      match b7 {
        False ↦
          match b6 {
            False ↦
              match b5 {
                False ↦ Proved;
                True ↦
                  match b4 {
                    False ↦
                      match b3 {
                        False ↦ Proved;
                        True ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦ Proved;
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦ Proved;
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              }
                          }
                      };
                    True ↦
                      match b3 {
                        False ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              }
                          };
                        True ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦ Proved
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦ Proved
                              }
                          }
                      }
                  }
              };
            True ↦
              match b5 {
                False ↦
                  match b4 {
                    False ↦
                      match b3 {
                        False ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              }
                          };
                        True ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              }
                          }
                      };
                    True ↦
                      match b3 {
                        False ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              }
                          };
                        True ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              };
                            True ↦ Proved
                          }
                      }
                  };
                True ↦
                  match b4 {
                    False ↦
                      match b3 {
                        False ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              }
                          };
                        True ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              }
                          }
                      };
                    True ↦
                      match b3 {
                        False ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              };
                            True ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              }
                          };
                        True ↦
                          match b2 {
                            False ↦
                              match b1 {
                                False ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  };
                                True ↦
                                  match b0 {
                                    False ↦ Proved;
                                    True ↦ Proved
                                  }
                              };
                            True ↦ Proved
                          }
                      }
                  }
              }
          };
        True ↦ Proved
      }
  }
```

`decode_group_bridge` replaces the symbols and the remaining decoding
that `decode_group` receives by equal ones. The decoding law uses it to
put the symbols `symbol_of_alphabet` computes in place of the symbols of
the encoded text.

```ken
theorem decode_group_bridge
      (c1 : Symbol)
      (d1 : Symbol)
      (c2 : Symbol)
      (d2 : Symbol)
      (c3 : Symbol)
      (d3 : Symbol)
      (c4 : Symbol)
      (d4 : Symbol)
      (rest : List Octet)
      (later : Option (List Octet))
      (later2 : Option (List Octet))
      (e1 : Equal Symbol c1 d1)
      (e2 : Equal Symbol c2 d2)
      (e3 : Equal Symbol c3 d3)
      (e4 : Equal Symbol c4 d4)
      (e5 : Equal (Option (List Octet)) later later2)
    : Equal
        (Option (List Octet))
        (decode_group c1 c2 c3 c4 rest later)
        (decode_group d1 d2 d3 d4 rest later2) =
  J
    (λz _.
      Equal
        (Option (List Octet))
        (decode_group c1 c2 c3 c4 rest later)
        (decode_group z d2 d3 d4 rest later2))
    (J
      (λz _.
        Equal
          (Option (List Octet))
          (decode_group c1 c2 c3 c4 rest later)
          (decode_group c1 z d3 d4 rest later2))
      (J
        (λz _.
          Equal
            (Option (List Octet))
            (decode_group c1 c2 c3 c4 rest later)
            (decode_group c1 c2 z d4 rest later2))
        (J
          (λz _.
            Equal
              (Option (List Octet))
              (decode_group c1 c2 c3 c4 rest later)
              (decode_group c1 c2 c3 z rest later2))
          (J
            (λz _.
              Equal
                (Option (List Octet))
                (decode_group c1 c2 c3 c4 rest later)
                (decode_group c1 c2 c3 c4 rest z))
            Refl
            e5)
          e4)
        e3)
      e2)
    e1
```

The strictness law runs the other way. The `_respelled` lemmas say that
re-encoding the octets a group yields gives back the alphabet octets of
its sextets. The padded cases need their fill check: a nonzero fill bit
would be lost by the join, and the fill check is what restores it as a
zero.

```ken
theorem full_group_respelled
      (s1 : Sextet) (s2 : Sextet) (s3 : Sextet) (s4 : Sextet) (ys : List Octet)
    : Equal
        (List Octet)
        (base64_encode
          (Cons Octet (join_first s1 s2)
          (Cons Octet (join_second s2 s3)
          (Cons Octet (join_third s3 s4)
          ys))))
        (Cons Octet (alphabet s1)
        (Cons Octet (alphabet s2)
        (Cons Octet (alphabet s3)
        (Cons Octet (alphabet s4)
        (base64_encode ys))))) =
  match s1 {
    MkSextet p5 p4 p3 p2 p1 p0 ↦
      match s2 {
        MkSextet q5 q4 q3 q2 q1 q0 ↦
          match s3 {
            MkSextet r5 r4 r3 r2 r1 r0 ↦
              match s4 {
                MkSextet u5 u4 u3 u2 u1 u0 ↦ Refl
              }
          }
      }
  }

theorem one_octet_respelled
      (s1 : Sextet) (s2 : Sextet)
    : Equal Bool (low_four_clear s2) True
      → Equal
        (List Octet)
        (base64_encode (Cons Octet (join_first s1 s2) (Nil Octet)))
        (Cons Octet (alphabet s1)
        (Cons Octet (alphabet s2)
        (Cons Octet pad_octet
        (Cons Octet pad_octet
        (Nil Octet))))) =
  match s1 {
    MkSextet p5 p4 p3 p2 p1 p0 ↦
      match s2 {
        MkSextet q5 q4 q3 q2 q1 q0 ↦
          match q3 {
            True ↦ λclear. absurd clear;
            False ↦
              match q2 {
                True ↦ λclear. absurd clear;
                False ↦
                  match q1 {
                    True ↦ λclear. absurd clear;
                    False ↦
                      match q0 {
                        True ↦ λclear. absurd clear;
                        False ↦ λclear. Refl
                      }
                  }
              }
          }
      }
  }

theorem two_octet_respelled
      (s1 : Sextet) (s2 : Sextet) (s3 : Sextet)
    : Equal Bool (low_two_clear s3) True
      → Equal
        (List Octet)
        (base64_encode
          (Cons Octet (join_first s1 s2) (Cons Octet (join_second s2 s3) (Nil Octet))))
        (Cons Octet (alphabet s1)
        (Cons Octet (alphabet s2)
        (Cons Octet (alphabet s3)
        (Cons Octet pad_octet
        (Nil Octet))))) =
  match s1 {
    MkSextet p5 p4 p3 p2 p1 p0 ↦
      match s2 {
        MkSextet q5 q4 q3 q2 q1 q0 ↦
          match s3 {
            MkSextet r5 r4 r3 r2 r1 r0 ↦
              match r1 {
                True ↦ λclear. absurd clear;
                False ↦
                  match r0 {
                    True ↦ λclear. absurd clear;
                    False ↦ λclear. Refl
                  }
              }
          }
      }
  }
```

`cells_bridge` assembles four equal octets and an equal tail into equal
lists. `respell_bridge` moves a re-encoding along the decoded payload.
`payload_or_empty` reads the payload out of `Some`, so that `cong` can
turn an equality of decodings into an equality of payloads.

```ken
theorem cells_bridge
      (o1 : Octet)
      (o2 : Octet)
      (o3 : Octet)
      (o4 : Octet)
      (t1 : Octet)
      (t2 : Octet)
      (t3 : Octet)
      (t4 : Octet)
      (tail : List Octet)
      (rest : List Octet)
      (e1 : Equal Octet o1 t1)
      (e2 : Equal Octet o2 t2)
      (e3 : Equal Octet o3 t3)
      (e4 : Equal Octet o4 t4)
      (e5 : Equal (List Octet) tail rest)
    : Equal
        (List Octet)
        (Cons Octet o1 (Cons Octet o2 (Cons Octet o3 (Cons Octet o4 tail))))
        (Cons Octet t1 (Cons Octet t2 (Cons Octet t3 (Cons Octet t4 rest)))) =
  J
    (λz _.
      Equal
        (List Octet)
        (Cons Octet o1 (Cons Octet o2 (Cons Octet o3 (Cons Octet o4 tail))))
        (Cons Octet z (Cons Octet t2 (Cons Octet t3 (Cons Octet t4 rest)))))
    (J
      (λz _.
        Equal
          (List Octet)
          (Cons Octet o1 (Cons Octet o2 (Cons Octet o3 (Cons Octet o4 tail))))
          (Cons Octet o1 (Cons Octet z (Cons Octet t3 (Cons Octet t4 rest)))))
      (J
        (λz _.
          Equal
            (List Octet)
            (Cons Octet o1 (Cons Octet o2 (Cons Octet o3 (Cons Octet o4 tail))))
            (Cons Octet o1 (Cons Octet o2 (Cons Octet z (Cons Octet t4 rest)))))
        (J
          (λz _.
            Equal
              (List Octet)
              (Cons Octet o1 (Cons Octet o2 (Cons Octet o3 (Cons Octet o4 tail))))
              (Cons Octet o1 (Cons Octet o2 (Cons Octet o3 (Cons Octet z rest)))))
          (J
            (λz _.
              Equal
                (List Octet)
                (Cons Octet o1 (Cons Octet o2 (Cons Octet o3 (Cons Octet o4 tail))))
                (Cons Octet o1 (Cons Octet o2 (Cons Octet o3 (Cons Octet o4 z)))))
            (Refl)
            e5)
          e4)
        e3)
      e2)
    e1

theorem respell_bridge
      (rows : List Octet)
      (xs : List Octet)
      (text : List Octet)
      (decoded : Equal (Option (List Octet)) (Some (List Octet) rows) (Some (List Octet) xs))
      (respelled : Equal (List Octet) (base64_encode rows) text)
    : Equal (List Octet) (base64_encode xs) text =
  J
    (λz _. Equal (List Octet) (base64_encode z) text)
    respelled
    (cong
      (Option (List Octet))
      (List Octet)
      (Some (List Octet) rows)
      (Some (List Octet) xs)
      payload_or_empty
      decoded)

fn payload_or_empty (decoded : Option (List Octet)) : List Octet =
  match decoded {
    None ↦ Nil Octet;
    Some payload ↦ payload
  }
```

`group_dispatch` is the strictness law for one group. It splits on the
four symbols and the remaining decoding exactly as `decode_group` does.
A refused combination contradicts the accepted decode, and an accepted
one is re-spelled in `full_group_case`, `one_octet_case` or
`two_octet_case`. The two padded cases first split on the answer of their
fill check.

```ken
theorem group_dispatch
      (c1 : Symbol)
      (c2 : Symbol)
      (c3 : Symbol)
      (c4 : Symbol)
      (rest : List Octet)
      (later : Option (List Octet))
    : (t1 : Octet)
      → (t2 : Octet)
      → (t3 : Octet)
      → (t4 : Octet)
      → Equal Bool (symbol_spelled t1 c1) True
      → Equal Bool (symbol_spelled t2 c2) True
      → Equal Bool (symbol_spelled t3 c3) True
      → Equal Bool (symbol_spelled t4 c4) True
      → ((ys : List Octet)
          → Equal
          (Option (List Octet))
          later
          (Some (List Octet) ys)
          → Equal
          (List Octet)
          (base64_encode ys)
          rest)
      → (xs : List Octet)
      → Equal (Option (List Octet)) (decode_group c1 c2 c3 c4 rest later) (Some (List Octet) xs)
      → Equal
        (List Octet)
        (base64_encode xs)
        (Cons Octet t1 (Cons Octet t2 (Cons Octet t3 (Cons Octet t4 rest)))) =
  match c1 {
    SymbolValue s1 ↦
      match c2 {
        SymbolValue s2 ↦
          match c3 {
            SymbolValue s3 ↦
              match c4 {
                SymbolValue s4 ↦
                  match later {
                    None ↦
                      λt1 t2 t3 t4 k1 k2 k3 k4 later_respelled xs accepted. absurd accepted;
                    Some ys ↦
                      λt1 t2 t3 t4 k1 k2 k3 k4 later_respelled xs accepted.
                        full_group_case
                          s1
                          s2
                          s3
                          s4
                          ys
                          t1
                          t2
                          t3
                          t4
                          rest
                          (octet_eq_sound (alphabet s1) t1 k1)
                          (octet_eq_sound (alphabet s2) t2 k2)
                          (octet_eq_sound (alphabet s3) t3 k3)
                          (octet_eq_sound (alphabet s4) t4 k4)
                          (later_respelled ys Refl)
                          xs
                          accepted
                  };
                SymbolPad ↦
                  match rest {
                    Nil ↦
                      λt1 t2 t3 t4 k1 k2 k3 k4 later_respelled xs accepted.
                        two_octet_case
                          s1
                          s2
                          s3
                          (low_two_clear s3)
                          Refl
                          t1
                          t2
                          t3
                          t4
                          (octet_eq_sound (alphabet s1) t1 k1)
                          (octet_eq_sound (alphabet s2) t2 k2)
                          (octet_eq_sound (alphabet s3) t3 k3)
                          (octet_eq_sound pad_octet t4 k4)
                          xs
                          accepted;
                    Cons _ _ ↦
                      λt1 t2 t3 t4 k1 k2 k3 k4 later_respelled xs accepted. absurd accepted
                  };
                SymbolBad ↦
                  λt1 t2 t3 t4 k1 k2 k3 k4 later_respelled xs accepted. absurd accepted
              };
            SymbolPad ↦
              match c4 {
                SymbolValue _ ↦
                  λt1 t2 t3 t4 k1 k2 k3 k4 later_respelled xs accepted. absurd accepted;
                SymbolPad ↦
                  match rest {
                    Nil ↦
                      λt1 t2 t3 t4 k1 k2 k3 k4 later_respelled xs accepted.
                        one_octet_case
                          s1
                          s2
                          (low_four_clear s2)
                          Refl
                          t1
                          t2
                          t3
                          t4
                          (octet_eq_sound (alphabet s1) t1 k1)
                          (octet_eq_sound (alphabet s2) t2 k2)
                          (octet_eq_sound pad_octet t3 k3)
                          (octet_eq_sound pad_octet t4 k4)
                          xs
                          accepted;
                    Cons _ _ ↦
                      λt1 t2 t3 t4 k1 k2 k3 k4 later_respelled xs accepted. absurd accepted
                  };
                SymbolBad ↦
                  λt1 t2 t3 t4 k1 k2 k3 k4 later_respelled xs accepted. absurd accepted
              };
            SymbolBad ↦ λt1 t2 t3 t4 k1 k2 k3 k4 later_respelled xs accepted. absurd accepted
          };
        SymbolPad ↦ λt1 t2 t3 t4 k1 k2 k3 k4 later_respelled xs accepted. absurd accepted;
        SymbolBad ↦ λt1 t2 t3 t4 k1 k2 k3 k4 later_respelled xs accepted. absurd accepted
      };
    SymbolPad ↦ λt1 t2 t3 t4 k1 k2 k3 k4 later_respelled xs accepted. absurd accepted;
    SymbolBad ↦ λt1 t2 t3 t4 k1 k2 k3 k4 later_respelled xs accepted. absurd accepted
  }

theorem full_group_case
      (s1 : Sextet)
      (s2 : Sextet)
      (s3 : Sextet)
      (s4 : Sextet)
      (ys : List Octet)
      (t1 : Octet)
      (t2 : Octet)
      (t3 : Octet)
      (t4 : Octet)
      (rest : List Octet)
      (e1 : Equal Octet (alphabet s1) t1)
      (e2 : Equal Octet (alphabet s2) t2)
      (e3 : Equal Octet (alphabet s3) t3)
      (e4 : Equal Octet (alphabet s4) t4)
      (later_respelled : Equal (List Octet) (base64_encode ys) rest)
      (xs : List Octet)
      (accepted : Equal
        (Option (List Octet))
        (full_group s1 s2 s3 s4 (Some (List Octet) ys))
        (Some (List Octet) xs))
    : Equal
        (List Octet)
        (base64_encode xs)
        (Cons Octet t1 (Cons Octet t2 (Cons Octet t3 (Cons Octet t4 rest)))) =
  let
    rows =
      Cons Octet (join_first s1 s2)
      (Cons Octet (join_second s2 s3)
      (Cons Octet (join_third s3 s4)
      ys));
    cells =
      Cons Octet (alphabet s1)
      (Cons Octet (alphabet s2)
      (Cons Octet (alphabet s3)
      (Cons Octet (alphabet s4)
      (base64_encode ys))));
    text = Cons Octet t1 (Cons Octet t2 (Cons Octet t3 (Cons Octet t4 rest)))
  in
    respell_bridge
      rows
      xs
      text
      accepted
      (trans
        (List Octet)
        (base64_encode rows)
        cells
        text
        (full_group_respelled s1 s2 s3 s4 ys)
        (cells_bridge
          (alphabet s1)
          (alphabet s2)
          (alphabet s3)
          (alphabet s4)
          t1
          t2
          t3
          t4
          (base64_encode ys)
          rest
          e1
          e2
          e3
          e4
          later_respelled))

theorem one_octet_case
      (s1 : Sextet) (s2 : Sextet) (clear : Bool)
    : Equal Bool (low_four_clear s2) clear
      → (t1 : Octet)
      → (t2 : Octet)
      → (t3 : Octet)
      → (t4 : Octet)
      → Equal Octet (alphabet s1) t1
      → Equal Octet (alphabet s2) t2
      → Equal Octet pad_octet t3
      → Equal Octet pad_octet t4
      → (xs : List Octet)
      → Equal (Option (List Octet)) (one_octet_tail clear s1 s2) (Some (List Octet) xs)
      → Equal
        (List Octet)
        (base64_encode xs)
        (Cons Octet t1 (Cons Octet t2 (Cons Octet t3 (Cons Octet t4 (Nil Octet))))) =
  match clear {
    True ↦
      λcleared t1 t2 t3 t4 e1 e2 e3 e4 xs accepted.
        let
          rows = Cons Octet (join_first s1 s2) (Nil Octet);
          cells =
            Cons Octet (alphabet s1)
            (Cons Octet (alphabet s2)
            (Cons Octet pad_octet
            (Cons Octet pad_octet
            (Nil Octet))));
          text = Cons Octet t1 (Cons Octet t2 (Cons Octet t3 (Cons Octet t4 (Nil Octet))))
        in
          respell_bridge
            rows
            xs
            text
            accepted
            (trans
              (List Octet)
              (base64_encode rows)
              cells
              text
              (one_octet_respelled s1 s2 cleared)
              (cells_bridge
                (alphabet s1)
                (alphabet s2)
                pad_octet
                pad_octet
                t1
                t2
                t3
                t4
                (Nil Octet)
                (Nil Octet)
                e1
                e2
                e3
                e4
                Proved));
    False ↦ λcleared t1 t2 t3 t4 e1 e2 e3 e4 xs accepted. absurd accepted
  }

theorem two_octet_case
      (s1 : Sextet) (s2 : Sextet) (s3 : Sextet) (clear : Bool)
    : Equal Bool (low_two_clear s3) clear
      → (t1 : Octet)
      → (t2 : Octet)
      → (t3 : Octet)
      → (t4 : Octet)
      → Equal Octet (alphabet s1) t1
      → Equal Octet (alphabet s2) t2
      → Equal Octet (alphabet s3) t3
      → Equal Octet pad_octet t4
      → (xs : List Octet)
      → Equal (Option (List Octet)) (two_octet_tail clear s1 s2 s3) (Some (List Octet) xs)
      → Equal
        (List Octet)
        (base64_encode xs)
        (Cons Octet t1 (Cons Octet t2 (Cons Octet t3 (Cons Octet t4 (Nil Octet))))) =
  match clear {
    True ↦
      λcleared t1 t2 t3 t4 e1 e2 e3 e4 xs accepted.
        let
          rows = Cons Octet (join_first s1 s2) (Cons Octet (join_second s2 s3) (Nil Octet));
          cells =
            Cons Octet (alphabet s1)
            (Cons Octet (alphabet s2)
            (Cons Octet (alphabet s3)
            (Cons Octet pad_octet
            (Nil Octet))));
          text = Cons Octet t1 (Cons Octet t2 (Cons Octet t3 (Cons Octet t4 (Nil Octet))))
        in
          respell_bridge
            rows
            xs
            text
            accepted
            (trans
              (List Octet)
              (base64_encode rows)
              cells
              text
              (two_octet_respelled s1 s2 s3 cleared)
              (cells_bridge
                (alphabet s1)
                (alphabet s2)
                (alphabet s3)
                pad_octet
                t1
                t2
                t3
                t4
                (Nil Octet)
                (Nil Octet)
                e1
                e2
                e3
                e4
                Proved));
    False ↦ λcleared t1 t2 t3 t4 e1 e2 e3 e4 xs accepted. absurd accepted
  }
```

`decoded_text_respelled` is the induction behind `base64_encode_decode`.
It walks the text four octets at a time; texts that end inside a group
are never accepted, and a full group hands the rest of the text to the
recursive call.

```ken
theorem decoded_text_respelled
      (text : List Octet)
    : (xs : List Octet)
      → Equal (Option (List Octet)) (base64_decode text) (Some (List Octet) xs)
      → Equal (List Octet) (base64_encode xs) text =
  match text {
    Nil ↦ λxs accepted. respell_bridge (Nil Octet) xs (Nil Octet) accepted Proved;
    Cons t1 after_1 ↦
      match after_1 {
        Nil ↦ λxs accepted. absurd accepted;
        Cons t2 after_2 ↦
          match after_2 {
            Nil ↦ λxs accepted. absurd accepted;
            Cons t3 after_3 ↦
              match after_3 {
                Nil ↦ λxs accepted. absurd accepted;
                Cons t4 rest ↦
                  λxs accepted.
                    group_dispatch
                      (symbol_of t1)
                      (symbol_of t2)
                      (symbol_of t3)
                      (symbol_of t4)
                      rest
                      (base64_decode rest)
                      t1
                      t2
                      t3
                      t4
                      (symbol_of_spelled t1)
                      (symbol_of_spelled t2)
                      (symbol_of_spelled t3)
                      (symbol_of_spelled t4)
                      (λys later_accepted. decoded_text_respelled rest ys later_accepted)
                      xs
                      accepted
              }
          }
      }
  }
```

## 3. Using it

The ASCII text `Man` encodes to `TWFu`, `Ma` to `TWE=` and `M` to `TQ==`.
Each of these decodes back to `Some` of its payload, and the empty text
decodes to `Some` of the empty payload. The text `TWF=` is refused: its
third symbol `F` has a nonzero fill bit, and the canonical spelling of
`Ma` is `TWE=`.

A client that compares encoded texts can rely on the strictness law: two
accepted texts with the same payload are the same text. The proof
re-encodes the payload in both directions.

```ken example
import Core.Logic.Transport (sym, trans)

import Protocol.Encoding.Base64 (base64_encode, base64_decode, base64_encode_decode)

import Protocol.Encoding.Varint (Octet)

theorem one_spelling
      (text : List Octet)
      (other : List Octet)
      (payload : List Octet)
      (read_text : Equal (Option (List Octet)) (base64_decode text) (Some (List Octet) payload))
      (read_other : Equal
        (Option (List Octet))
        (base64_decode other)
        (Some (List Octet) payload))
    : Equal (List Octet) text other =
  trans
    (List Octet)
    text
    (base64_encode payload)
    other
    (sym
      (List Octet)
      (base64_encode payload)
      text
      (base64_encode_decode text payload read_text))
    (base64_encode_decode other payload read_other)
```

A client that wraps output at a fixed width can budget the text from the
payload length alone with `base64_encode_length`.

## 4. Laws & proofs

`base64_encode_length` is proved by induction on the payload, three
octets at a time. The empty payload and the two short groups close by
computation. For a full group both sides gain four successors: on the
left from the four alphabet octets, on the right because
`base64_quanta` gains one and `mul` by four adds four. `cong` lifts the
recursive law under those successors.

`base64_decode_encode` is proved by the same induction. In each case the
proof splits the payload octets into their bits, so that cutting them
into sextets and joining the sextets back computes to the original
octets. The decoder sees `symbol_of` applied to alphabet octets, and
`decode_group_bridge` replaces those symbols by the sextets themselves,
using `symbol_of_alphabet`. For a full group the bridge also replaces the
decoding of the remaining text by the recursive law. What is left
computes to the payload.

`base64_encode_decode` is proved by induction on the text, four octets
at a time, in `decoded_text_respelled`. A text that ends inside a group
decodes to `None`, which contradicts the accepted decode. For a group of
four, `group_dispatch` receives the four symbols together with
`symbol_of_spelled` for each, and the recursive law for the remaining
text. A symbol that `symbol_of_spelled` vouches for is turned into an
equality of octets by Varint's `octet_eq_sound`. An accepted group is
then re-spelled from its sextets by the matching `_respelled` lemma, and
`respell_bridge` carries that re-encoding to the payload the decode
reported.

The two padded cases are where strictness is proved. Their
`_respelled` lemmas split the fill bits, and a nonzero bit contradicts
the fill check. A decoder that skipped the fill check would leave those
cases unprovable, which is why the law holds only for the strict
decoder.

## 5. Design notes

The codec splits octets with their Boolean fields rather than with
integer division and remainders. Every step is then a fixed rewiring of
bits that the reader can check against the bit order of the standard,
and the proofs compute instead of reasoning about arithmetic. Only the
length law mentions arithmetic, through `mul`.

The alphabet and the classification of text octets are written as
decision trees on bits rather than as searches through a list of the 64
symbols. A search would need a proof about the list's contents for every
symbol. A tree makes both alphabet lemmas a finite case split in which
every leaf computes.

The decoder classifies each octet into a `Symbol` before it judges a
group. This separates the two questions a strict decoder asks, which
symbol an octet spells and whether a group of symbols is a legal
spelling, and the strictness proof follows the same split:
`symbol_of_spelled` answers the first, `group_dispatch` the second.

Line wrapping, missing padding and concatenated padded segments are
client concerns: RFC 4648 §3 lets the specification that uses the
encoding relax its rules for line breaks and padding. A client
can split its input after each padded group, append missing padding, or
drop line breaks, and then hand each segment to the strict decoder.
Padding cannot repair nonzero fill bits, so such text is refused however
the client normalizes it.

## 6. References

- **Ken specification** —
  [Protocol encoding: Base64 over octets](../../../../spec/50-stdlib/73-protocol-encoding.md)
  — §5: the operations, the alphabet, the strict decoding rules and the
  three laws.
- **Octet provider** —
  [Unsigned varints](Varint.ken.md)
  — `Octet`, `MkOctet`, `octet_eq` and `octet_eq_sound`.
- **List provider** —
  [Lists](../../Data/Collections/List.ken.md)
  — `length`.
- **Arithmetic provider** —
  [Nat arithmetic](../../Data/Numeric/Nat/Arithmetic.ken.md)
  — `mul`.
- **Transport provider** —
  [Transport](../../Core/Logic/Transport.ken.md)
  — `cong` and `trans`, and `sym` in the usage example.
- **RFC 4648: The Base16, Base32, and Base64 Data Encodings** —
  S. Josefsson, IETF, 2006 — <https://www.rfc-editor.org/rfc/rfc4648>
  — §4 defines the alphabet and padding, and §3.5 the canonical
  encoding with zero fill bits.
- **Base64** — Wikipedia — <https://en.wikipedia.org/wiki/Base64>
  — orientation: the variants of the alphabet and where each is used.

## 7. Trust & derivation

1. **Public API.** The operations `base64_encode`, `base64_decode` and
   `base64_quanta`, and three checked laws, `base64_decode_encode`,
   `base64_encode_length` and `base64_encode_decode`. `Sextet`, `Symbol`,
   the alphabet tables, the bit-group steps, the group judge and the
   proof steps are private.
2. **Source map.**

   | Reader task | Section |
   |---|---|
   | Encode or decode text | [Encoding and decoding](#encoding-and-decoding) |
   | Read the three laws | [The laws](#the-laws) |
   | Check the bit order | [Splitting and joining bit groups](#splitting-and-joining-bit-groups) |
   | Check the alphabet | [The alphabet](#the-alphabet) |
   | See what the decoder refuses | [Strict groups](#strict-groups) |
   | Follow the proofs | [Proof steps](#proof-steps), [§4](#4-laws--proofs) |
   | See why bits rather than arithmetic | [§5](#5-design-notes) |
   | Check trust and validation | [§7](#7-trust--derivation), items 4 and 5 |

3. **Derivation.** `Bool`, `List`, `Option`, `Nat` and Varint's `Octet`
   are existing carriers. Encoding and decoding are structural recursion
   on the list, three or four elements at a time, over Boolean case
   splits. The proofs use `Refl`, `Proved`, `absurd`, `J`, `cong`,
   `trans`, the recursive laws and Varint's `octet_eq_sound`.
4. **Trusted-base delta.** Zero: the three laws and every proof step
   have checked bodies, and the package adds no `Axiom`, postulate,
   primitive, class or foreign operation. Inherited trust from the
   prelude and the providers stays distinct from local trust.
5. **Validation.** The
   [Base64 seed](../../../../conformance/stdlib/protocol-encoding/seed-base64.md)
   states the canonical vectors `Man`, `Ma`, `M` and the empty payload in
   both directions, decoding fixed text rather than the encoder's output,
   and the refusal of `TWF=`, whose nonzero fill bit only a strict
   decoder notices. The package's own test compares exact trusted
   identity sets across the package load, applies the three laws to open
   clients, runs the seed, and shows that a decoder accepting nonzero
   fill bits leaves the strictness law unprovable and that a decoder with
   two alphabet entries swapped leaves the decoding law unprovable. The
   package test is not an official conformance run or CI.
