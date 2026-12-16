# Structural 32-bit words

`Word32` supplies the fixed-width Boolean operations used by
[`Protocol.Encoding.Sha256`](Sha256.ken.md). It has no opaque integer
representation and uses no host bitwise primitive.

## 1. Operations

A word stores fields `bit0` through `bit31`, least significant first.
The fixed rotations wrap and the fixed right shifts insert zero bits.
The exported amounts are the ones SHA-256 uses; selection of a run-time
shift count is not part of this package. Addition drops the carry out
of bit 31. Big-endian conversion takes or returns four octets in order
from the most significant octet to the least significant octet.

```ken
import Core.Classes.LawfulClasses (bool_and, bool_not, bool_or)

import Protocol.Encoding.Varint (Octet, MkOctet)

pub fn word32_and (left : Word32) (right : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      match right {
        MkWord32
        y0
        y1
        y2
        y3
        y4
        y5
        y6
        y7
        y8
        y9
        y10
        y11
        y12
        y13
        y14
        y15
        y16
        y17
        y18
        y19
        y20
        y21
        y22
        y23
        y24
        y25
        y26
        y27
        y28
        y29
        y30
        y31 ↦
          MkWord32
            (bool_and x0 y0)
            (bool_and x1 y1)
            (bool_and x2 y2)
            (bool_and x3 y3)
            (bool_and x4 y4)
            (bool_and x5 y5)
            (bool_and x6 y6)
            (bool_and x7 y7)
            (bool_and x8 y8)
            (bool_and x9 y9)
            (bool_and x10 y10)
            (bool_and x11 y11)
            (bool_and x12 y12)
            (bool_and x13 y13)
            (bool_and x14 y14)
            (bool_and x15 y15)
            (bool_and x16 y16)
            (bool_and x17 y17)
            (bool_and x18 y18)
            (bool_and x19 y19)
            (bool_and x20 y20)
            (bool_and x21 y21)
            (bool_and x22 y22)
            (bool_and x23 y23)
            (bool_and x24 y24)
            (bool_and x25 y25)
            (bool_and x26 y26)
            (bool_and x27 y27)
            (bool_and x28 y28)
            (bool_and x29 y29)
            (bool_and x30 y30)
            (bool_and x31 y31)
      }
  }

pub fn word32_xor (left : Word32) (right : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      match right {
        MkWord32
        y0
        y1
        y2
        y3
        y4
        y5
        y6
        y7
        y8
        y9
        y10
        y11
        y12
        y13
        y14
        y15
        y16
        y17
        y18
        y19
        y20
        y21
        y22
        y23
        y24
        y25
        y26
        y27
        y28
        y29
        y30
        y31 ↦
          MkWord32
            (bit_xor x0 y0)
            (bit_xor x1 y1)
            (bit_xor x2 y2)
            (bit_xor x3 y3)
            (bit_xor x4 y4)
            (bit_xor x5 y5)
            (bit_xor x6 y6)
            (bit_xor x7 y7)
            (bit_xor x8 y8)
            (bit_xor x9 y9)
            (bit_xor x10 y10)
            (bit_xor x11 y11)
            (bit_xor x12 y12)
            (bit_xor x13 y13)
            (bit_xor x14 y14)
            (bit_xor x15 y15)
            (bit_xor x16 y16)
            (bit_xor x17 y17)
            (bit_xor x18 y18)
            (bit_xor x19 y19)
            (bit_xor x20 y20)
            (bit_xor x21 y21)
            (bit_xor x22 y22)
            (bit_xor x23 y23)
            (bit_xor x24 y24)
            (bit_xor x25 y25)
            (bit_xor x26 y26)
            (bit_xor x27 y27)
            (bit_xor x28 y28)
            (bit_xor x29 y29)
            (bit_xor x30 y30)
            (bit_xor x31 y31)
      }
  }

pub fn word32_not (left : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      MkWord32
        (bool_not x0)
        (bool_not x1)
        (bool_not x2)
        (bool_not x3)
        (bool_not x4)
        (bool_not x5)
        (bool_not x6)
        (bool_not x7)
        (bool_not x8)
        (bool_not x9)
        (bool_not x10)
        (bool_not x11)
        (bool_not x12)
        (bool_not x13)
        (bool_not x14)
        (bool_not x15)
        (bool_not x16)
        (bool_not x17)
        (bool_not x18)
        (bool_not x19)
        (bool_not x20)
        (bool_not x21)
        (bool_not x22)
        (bool_not x23)
        (bool_not x24)
        (bool_not x25)
        (bool_not x26)
        (bool_not x27)
        (bool_not x28)
        (bool_not x29)
        (bool_not x30)
        (bool_not x31)
  }

pub fn word32_add (left : Word32) (right : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      match right {
        MkWord32
        y0
        y1
        y2
        y3
        y4
        y5
        y6
        y7
        y8
        y9
        y10
        y11
        y12
        y13
        y14
        y15
        y16
        y17
        y18
        y19
        y20
        y21
        y22
        y23
        y24
        y25
        y26
        y27
        y28
        y29
        y30
        y31 ↦
          let
            carry_0 = False;
            p0 = bit_xor x0 y0;
            sum_0 = bit_xor p0 carry_0;
            carry_1 = bool_or (bool_and x0 y0) (bool_and p0 carry_0);
            p1 = bit_xor x1 y1;
            sum_1 = bit_xor p1 carry_1;
            carry_2 = bool_or (bool_and x1 y1) (bool_and p1 carry_1);
            p2 = bit_xor x2 y2;
            sum_2 = bit_xor p2 carry_2;
            carry_3 = bool_or (bool_and x2 y2) (bool_and p2 carry_2);
            p3 = bit_xor x3 y3;
            sum_3 = bit_xor p3 carry_3;
            carry_4 = bool_or (bool_and x3 y3) (bool_and p3 carry_3);
            p4 = bit_xor x4 y4;
            sum_4 = bit_xor p4 carry_4;
            carry_5 = bool_or (bool_and x4 y4) (bool_and p4 carry_4);
            p5 = bit_xor x5 y5;
            sum_5 = bit_xor p5 carry_5;
            carry_6 = bool_or (bool_and x5 y5) (bool_and p5 carry_5);
            p6 = bit_xor x6 y6;
            sum_6 = bit_xor p6 carry_6;
            carry_7 = bool_or (bool_and x6 y6) (bool_and p6 carry_6);
            p7 = bit_xor x7 y7;
            sum_7 = bit_xor p7 carry_7;
            carry_8 = bool_or (bool_and x7 y7) (bool_and p7 carry_7);
            p8 = bit_xor x8 y8;
            sum_8 = bit_xor p8 carry_8;
            carry_9 = bool_or (bool_and x8 y8) (bool_and p8 carry_8);
            p9 = bit_xor x9 y9;
            sum_9 = bit_xor p9 carry_9;
            carry_10 = bool_or (bool_and x9 y9) (bool_and p9 carry_9);
            p10 = bit_xor x10 y10;
            sum_10 = bit_xor p10 carry_10;
            carry_11 = bool_or (bool_and x10 y10) (bool_and p10 carry_10);
            p11 = bit_xor x11 y11;
            sum_11 = bit_xor p11 carry_11;
            carry_12 = bool_or (bool_and x11 y11) (bool_and p11 carry_11);
            p12 = bit_xor x12 y12;
            sum_12 = bit_xor p12 carry_12;
            carry_13 = bool_or (bool_and x12 y12) (bool_and p12 carry_12);
            p13 = bit_xor x13 y13;
            sum_13 = bit_xor p13 carry_13;
            carry_14 = bool_or (bool_and x13 y13) (bool_and p13 carry_13);
            p14 = bit_xor x14 y14;
            sum_14 = bit_xor p14 carry_14;
            carry_15 = bool_or (bool_and x14 y14) (bool_and p14 carry_14);
            p15 = bit_xor x15 y15;
            sum_15 = bit_xor p15 carry_15;
            carry_16 = bool_or (bool_and x15 y15) (bool_and p15 carry_15);
            p16 = bit_xor x16 y16;
            sum_16 = bit_xor p16 carry_16;
            carry_17 = bool_or (bool_and x16 y16) (bool_and p16 carry_16);
            p17 = bit_xor x17 y17;
            sum_17 = bit_xor p17 carry_17;
            carry_18 = bool_or (bool_and x17 y17) (bool_and p17 carry_17);
            p18 = bit_xor x18 y18;
            sum_18 = bit_xor p18 carry_18;
            carry_19 = bool_or (bool_and x18 y18) (bool_and p18 carry_18);
            p19 = bit_xor x19 y19;
            sum_19 = bit_xor p19 carry_19;
            carry_20 = bool_or (bool_and x19 y19) (bool_and p19 carry_19);
            p20 = bit_xor x20 y20;
            sum_20 = bit_xor p20 carry_20;
            carry_21 = bool_or (bool_and x20 y20) (bool_and p20 carry_20);
            p21 = bit_xor x21 y21;
            sum_21 = bit_xor p21 carry_21;
            carry_22 = bool_or (bool_and x21 y21) (bool_and p21 carry_21);
            p22 = bit_xor x22 y22;
            sum_22 = bit_xor p22 carry_22;
            carry_23 = bool_or (bool_and x22 y22) (bool_and p22 carry_22);
            p23 = bit_xor x23 y23;
            sum_23 = bit_xor p23 carry_23;
            carry_24 = bool_or (bool_and x23 y23) (bool_and p23 carry_23);
            p24 = bit_xor x24 y24;
            sum_24 = bit_xor p24 carry_24;
            carry_25 = bool_or (bool_and x24 y24) (bool_and p24 carry_24);
            p25 = bit_xor x25 y25;
            sum_25 = bit_xor p25 carry_25;
            carry_26 = bool_or (bool_and x25 y25) (bool_and p25 carry_25);
            p26 = bit_xor x26 y26;
            sum_26 = bit_xor p26 carry_26;
            carry_27 = bool_or (bool_and x26 y26) (bool_and p26 carry_26);
            p27 = bit_xor x27 y27;
            sum_27 = bit_xor p27 carry_27;
            carry_28 = bool_or (bool_and x27 y27) (bool_and p27 carry_27);
            p28 = bit_xor x28 y28;
            sum_28 = bit_xor p28 carry_28;
            carry_29 = bool_or (bool_and x28 y28) (bool_and p28 carry_28);
            p29 = bit_xor x29 y29;
            sum_29 = bit_xor p29 carry_29;
            carry_30 = bool_or (bool_and x29 y29) (bool_and p29 carry_29);
            p30 = bit_xor x30 y30;
            sum_30 = bit_xor p30 carry_30;
            carry_31 = bool_or (bool_and x30 y30) (bool_and p30 carry_30);
            p31 = bit_xor x31 y31;
            sum_31 = bit_xor p31 carry_31
          in
            MkWord32
              sum_0
              sum_1
              sum_2
              sum_3
              sum_4
              sum_5
              sum_6
              sum_7
              sum_8
              sum_9
              sum_10
              sum_11
              sum_12
              sum_13
              sum_14
              sum_15
              sum_16
              sum_17
              sum_18
              sum_19
              sum_20
              sum_21
              sum_22
              sum_23
              sum_24
              sum_25
              sum_26
              sum_27
              sum_28
              sum_29
              sum_30
              sum_31
      }
  }

pub fn word32_rotr_2 (left : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      MkWord32
        x2
        x3
        x4
        x5
        x6
        x7
        x8
        x9
        x10
        x11
        x12
        x13
        x14
        x15
        x16
        x17
        x18
        x19
        x20
        x21
        x22
        x23
        x24
        x25
        x26
        x27
        x28
        x29
        x30
        x31
        x0
        x1
  }

pub fn word32_rotr_6 (left : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      MkWord32
        x6
        x7
        x8
        x9
        x10
        x11
        x12
        x13
        x14
        x15
        x16
        x17
        x18
        x19
        x20
        x21
        x22
        x23
        x24
        x25
        x26
        x27
        x28
        x29
        x30
        x31
        x0
        x1
        x2
        x3
        x4
        x5
  }

pub fn word32_rotr_7 (left : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      MkWord32
        x7
        x8
        x9
        x10
        x11
        x12
        x13
        x14
        x15
        x16
        x17
        x18
        x19
        x20
        x21
        x22
        x23
        x24
        x25
        x26
        x27
        x28
        x29
        x30
        x31
        x0
        x1
        x2
        x3
        x4
        x5
        x6
  }

pub fn word32_rotr_11 (left : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      MkWord32
        x11
        x12
        x13
        x14
        x15
        x16
        x17
        x18
        x19
        x20
        x21
        x22
        x23
        x24
        x25
        x26
        x27
        x28
        x29
        x30
        x31
        x0
        x1
        x2
        x3
        x4
        x5
        x6
        x7
        x8
        x9
        x10
  }

pub fn word32_rotr_13 (left : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      MkWord32
        x13
        x14
        x15
        x16
        x17
        x18
        x19
        x20
        x21
        x22
        x23
        x24
        x25
        x26
        x27
        x28
        x29
        x30
        x31
        x0
        x1
        x2
        x3
        x4
        x5
        x6
        x7
        x8
        x9
        x10
        x11
        x12
  }

pub fn word32_rotr_17 (left : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      MkWord32
        x17
        x18
        x19
        x20
        x21
        x22
        x23
        x24
        x25
        x26
        x27
        x28
        x29
        x30
        x31
        x0
        x1
        x2
        x3
        x4
        x5
        x6
        x7
        x8
        x9
        x10
        x11
        x12
        x13
        x14
        x15
        x16
  }

pub fn word32_rotr_18 (left : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      MkWord32
        x18
        x19
        x20
        x21
        x22
        x23
        x24
        x25
        x26
        x27
        x28
        x29
        x30
        x31
        x0
        x1
        x2
        x3
        x4
        x5
        x6
        x7
        x8
        x9
        x10
        x11
        x12
        x13
        x14
        x15
        x16
        x17
  }

pub fn word32_rotr_19 (left : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      MkWord32
        x19
        x20
        x21
        x22
        x23
        x24
        x25
        x26
        x27
        x28
        x29
        x30
        x31
        x0
        x1
        x2
        x3
        x4
        x5
        x6
        x7
        x8
        x9
        x10
        x11
        x12
        x13
        x14
        x15
        x16
        x17
        x18
  }

pub fn word32_rotr_22 (left : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      MkWord32
        x22
        x23
        x24
        x25
        x26
        x27
        x28
        x29
        x30
        x31
        x0
        x1
        x2
        x3
        x4
        x5
        x6
        x7
        x8
        x9
        x10
        x11
        x12
        x13
        x14
        x15
        x16
        x17
        x18
        x19
        x20
        x21
  }

pub fn word32_rotr_25 (left : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      MkWord32
        x25
        x26
        x27
        x28
        x29
        x30
        x31
        x0
        x1
        x2
        x3
        x4
        x5
        x6
        x7
        x8
        x9
        x10
        x11
        x12
        x13
        x14
        x15
        x16
        x17
        x18
        x19
        x20
        x21
        x22
        x23
        x24
  }

pub fn word32_shr_3 (left : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      MkWord32
        x3
        x4
        x5
        x6
        x7
        x8
        x9
        x10
        x11
        x12
        x13
        x14
        x15
        x16
        x17
        x18
        x19
        x20
        x21
        x22
        x23
        x24
        x25
        x26
        x27
        x28
        x29
        x30
        x31
        False
        False
        False
  }

pub fn word32_shr_10 (left : Word32) : Word32 =
  match left {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      MkWord32
        x10
        x11
        x12
        x13
        x14
        x15
        x16
        x17
        x18
        x19
        x20
        x21
        x22
        x23
        x24
        x25
        x26
        x27
        x28
        x29
        x30
        x31
        False
        False
        False
        False
        False
        False
        False
        False
        False
        False
  }

pub fn word32_of_octets_be
      (first : Octet) (second : Octet) (third : Octet) (fourth : Octet)
    : Word32 =
  match first {
    MkOctet a0 a1 a2 a3 a4 a5 a6 a7 ↦
      match second {
        MkOctet b0 b1 b2 b3 b4 b5 b6 b7 ↦
          match third {
            MkOctet c0 c1 c2 c3 c4 c5 c6 c7 ↦
              match fourth {
                MkOctet d0 d1 d2 d3 d4 d5 d6 d7 ↦
                  MkWord32
                    d0
                    d1
                    d2
                    d3
                    d4
                    d5
                    d6
                    d7
                    c0
                    c1
                    c2
                    c3
                    c4
                    c5
                    c6
                    c7
                    b0
                    b1
                    b2
                    b3
                    b4
                    b5
                    b6
                    b7
                    a0
                    a1
                    a2
                    a3
                    a4
                    a5
                    a6
                    a7
              }
          }
      }
  }

pub fn word32_octets_be
      (value : Word32)
    : (high : Octet) × (upper : Octet) × (lower : Octet) × Octet =
  match value {
    MkWord32
    x0
    x1
    x2
    x3
    x4
    x5
    x6
    x7
    x8
    x9
    x10
    x11
    x12
    x13
    x14
    x15
    x16
    x17
    x18
    x19
    x20
    x21
    x22
    x23
    x24
    x25
    x26
    x27
    x28
    x29
    x30
    x31 ↦
      (MkOctet x24 x25 x26 x27 x28 x29 x30 x31,
        MkOctet x16 x17 x18 x19 x20 x21 x22 x23,
        MkOctet x8 x9 x10 x11 x12 x13 x14 x15,
        MkOctet x0 x1 x2 x3 x4 x5 x6 x7)
  }

pub data Word32 : Type where {
  MkWord32 :
    (bit0 : Bool)
    → (bit1 : Bool)
    → (bit2 : Bool)
    → (bit3 : Bool)
    → (bit4 : Bool)
    → (bit5 : Bool)
    → (bit6 : Bool)
    → (bit7 : Bool)
    → (bit8 : Bool)
    → (bit9 : Bool)
    → (bit10 : Bool)
    → (bit11 : Bool)
    → (bit12 : Bool)
    → (bit13 : Bool)
    → (bit14 : Bool)
    → (bit15 : Bool)
    → (bit16 : Bool)
    → (bit17 : Bool)
    → (bit18 : Bool)
    → (bit19 : Bool)
    → (bit20 : Bool)
    → (bit21 : Bool)
    → (bit22 : Bool)
    → (bit23 : Bool)
    → (bit24 : Bool)
    → (bit25 : Bool)
    → (bit26 : Bool)
    → (bit27 : Bool)
    → (bit28 : Bool)
    → (bit29 : Bool)
    → (bit30 : Bool)
    → (bit31 : Bool)
    → Word32
}

export MkWord32

fn bit_xor (a : Bool) (b : Bool) : Bool =
  match a {
    False ↦ b;
    True ↦ bool_not b
  }
```

## 2. Derivation and proof boundary

Each rotation or shift is a fixed field expression, with no recursion
or integer decomposition. For addition, each field computes its sum
bit from the two input bits and the preceding carry. It sets the next
carry when both input bits are set, or when exactly one is set and the
preceding carry is set. No final carry is returned. The octet conversion
regroups fields without changing bit order within an octet.

There is no checked theorem here relating `word32_add` to modular
integer arithmetic. See [§73.7][sha-spec] for the SHA-256 contract and
its proof limits. This package adds no axioms, primitives, or classes.

[sha-spec]: ../../../../spec/50-stdlib/73-protocol-encoding.md#7-sha-256-over-octets
