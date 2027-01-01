# Every octet

`Data.Binary.EveryOctet` lists the 256 octets. What the kernel can compute for
each of them, one by one, then holds for an octet that is not known.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The kernel computes with an octet that it sees as a literal. About an unknown
octet `x` it knows little: not even that `uint8_to_int x` is a number from 0 to
255. So a claim such as "the octet that stands for a control octet is a capital
letter or a sign beside them" has no proof for `x`, although each of the 256
cases is a computation.

## Definition

`every_octet` holds 0 to 255. `is_octet x` says that `x` is one of them. That is
so for every octet that a program can have, but the kernel cannot see it for an
unknown one. So a theorem has to ask for it. `all_octets` is a test for each
octet of a list.

```ken
import Core.Classes.LawfulClasses
  (DecEq_instance_UInt8, IsTrue, and_true, bool_and, uint8_deceq_eq, uint8_deceq_sound)

import Core.Logic.Transport (cong, trans)

import Data.Collections.Derived (concat_map, contains, list_append)

-- Whether the kernel can see that `x` is one of the 256.

pub fn is_octet (x : UInt8) : Bool = contains UInt8 DecEq_instance_UInt8 x every_octet

pub fn all_octets (fits : UInt8 → Bool) (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ True;
    Cons first rest ↦ bool_and (fits first) (all_octets fits rest)
  }

-- The octets from 0 to 255.

pub const every_octet : List UInt8 = concat_map (List UInt8) UInt8 (λrow. row) rows

const rows : List (List UInt8) =
  (Cons (List UInt8) row_0
  (Cons (List UInt8) row_1
  (Cons (List UInt8) row_2
  (Cons (List UInt8) row_3
  (Cons (List UInt8) row_4
  (Cons (List UInt8) row_5
  (Cons (List UInt8) row_6
  (Cons (List UInt8) row_7
  (Cons (List UInt8) row_8
  (Cons (List UInt8) row_9
  (Cons (List UInt8) row_10
  (Cons (List UInt8) row_11
  (Cons (List UInt8) row_12
  (Cons (List UInt8) row_13
  (Cons (List UInt8) row_14
  (Cons (List UInt8) row_15
  (Nil (List UInt8))))))))))))))))))

const row_0 : List UInt8 =
  (Cons UInt8 0
  (Cons UInt8 1
  (Cons UInt8 2
  (Cons UInt8 3
  (Cons UInt8 4
  (Cons UInt8 5
  (Cons UInt8 6
  (Cons UInt8 7
  (Cons UInt8 8
  (Cons UInt8 9
  (Cons UInt8 10
  (Cons UInt8 11
  (Cons UInt8 12
  (Cons UInt8 13
  (Cons UInt8 14
  (Cons UInt8 15
  (Nil UInt8)))))))))))))))))

const row_1 : List UInt8 =
  (Cons UInt8 16
  (Cons UInt8 17
  (Cons UInt8 18
  (Cons UInt8 19
  (Cons UInt8 20
  (Cons UInt8 21
  (Cons UInt8 22
  (Cons UInt8 23
  (Cons UInt8 24
  (Cons UInt8 25
  (Cons UInt8 26
  (Cons UInt8 27
  (Cons UInt8 28
  (Cons UInt8 29
  (Cons UInt8 30
  (Cons UInt8 31
  (Nil UInt8)))))))))))))))))

const row_2 : List UInt8 =
  (Cons UInt8 32
  (Cons UInt8 33
  (Cons UInt8 34
  (Cons UInt8 35
  (Cons UInt8 36
  (Cons UInt8 37
  (Cons UInt8 38
  (Cons UInt8 39
  (Cons UInt8 40
  (Cons UInt8 41
  (Cons UInt8 42
  (Cons UInt8 43
  (Cons UInt8 44
  (Cons UInt8 45
  (Cons UInt8 46
  (Cons UInt8 47
  (Nil UInt8)))))))))))))))))

const row_3 : List UInt8 =
  (Cons UInt8 48
  (Cons UInt8 49
  (Cons UInt8 50
  (Cons UInt8 51
  (Cons UInt8 52
  (Cons UInt8 53
  (Cons UInt8 54
  (Cons UInt8 55
  (Cons UInt8 56
  (Cons UInt8 57
  (Cons UInt8 58
  (Cons UInt8 59
  (Cons UInt8 60
  (Cons UInt8 61
  (Cons UInt8 62
  (Cons UInt8 63
  (Nil UInt8)))))))))))))))))

const row_4 : List UInt8 =
  (Cons UInt8 64
  (Cons UInt8 65
  (Cons UInt8 66
  (Cons UInt8 67
  (Cons UInt8 68
  (Cons UInt8 69
  (Cons UInt8 70
  (Cons UInt8 71
  (Cons UInt8 72
  (Cons UInt8 73
  (Cons UInt8 74
  (Cons UInt8 75
  (Cons UInt8 76
  (Cons UInt8 77
  (Cons UInt8 78
  (Cons UInt8 79
  (Nil UInt8)))))))))))))))))

const row_5 : List UInt8 =
  (Cons UInt8 80
  (Cons UInt8 81
  (Cons UInt8 82
  (Cons UInt8 83
  (Cons UInt8 84
  (Cons UInt8 85
  (Cons UInt8 86
  (Cons UInt8 87
  (Cons UInt8 88
  (Cons UInt8 89
  (Cons UInt8 90
  (Cons UInt8 91
  (Cons UInt8 92
  (Cons UInt8 93
  (Cons UInt8 94
  (Cons UInt8 95
  (Nil UInt8)))))))))))))))))

const row_6 : List UInt8 =
  (Cons UInt8 96
  (Cons UInt8 97
  (Cons UInt8 98
  (Cons UInt8 99
  (Cons UInt8 100
  (Cons UInt8 101
  (Cons UInt8 102
  (Cons UInt8 103
  (Cons UInt8 104
  (Cons UInt8 105
  (Cons UInt8 106
  (Cons UInt8 107
  (Cons UInt8 108
  (Cons UInt8 109
  (Cons UInt8 110
  (Cons UInt8 111
  (Nil UInt8)))))))))))))))))

const row_7 : List UInt8 =
  (Cons UInt8 112
  (Cons UInt8 113
  (Cons UInt8 114
  (Cons UInt8 115
  (Cons UInt8 116
  (Cons UInt8 117
  (Cons UInt8 118
  (Cons UInt8 119
  (Cons UInt8 120
  (Cons UInt8 121
  (Cons UInt8 122
  (Cons UInt8 123
  (Cons UInt8 124
  (Cons UInt8 125
  (Cons UInt8 126
  (Cons UInt8 127
  (Nil UInt8)))))))))))))))))

const row_8 : List UInt8 =
  (Cons UInt8 128
  (Cons UInt8 129
  (Cons UInt8 130
  (Cons UInt8 131
  (Cons UInt8 132
  (Cons UInt8 133
  (Cons UInt8 134
  (Cons UInt8 135
  (Cons UInt8 136
  (Cons UInt8 137
  (Cons UInt8 138
  (Cons UInt8 139
  (Cons UInt8 140
  (Cons UInt8 141
  (Cons UInt8 142
  (Cons UInt8 143
  (Nil UInt8)))))))))))))))))

const row_9 : List UInt8 =
  (Cons UInt8 144
  (Cons UInt8 145
  (Cons UInt8 146
  (Cons UInt8 147
  (Cons UInt8 148
  (Cons UInt8 149
  (Cons UInt8 150
  (Cons UInt8 151
  (Cons UInt8 152
  (Cons UInt8 153
  (Cons UInt8 154
  (Cons UInt8 155
  (Cons UInt8 156
  (Cons UInt8 157
  (Cons UInt8 158
  (Cons UInt8 159
  (Nil UInt8)))))))))))))))))

const row_10 : List UInt8 =
  (Cons UInt8 160
  (Cons UInt8 161
  (Cons UInt8 162
  (Cons UInt8 163
  (Cons UInt8 164
  (Cons UInt8 165
  (Cons UInt8 166
  (Cons UInt8 167
  (Cons UInt8 168
  (Cons UInt8 169
  (Cons UInt8 170
  (Cons UInt8 171
  (Cons UInt8 172
  (Cons UInt8 173
  (Cons UInt8 174
  (Cons UInt8 175
  (Nil UInt8)))))))))))))))))

const row_11 : List UInt8 =
  (Cons UInt8 176
  (Cons UInt8 177
  (Cons UInt8 178
  (Cons UInt8 179
  (Cons UInt8 180
  (Cons UInt8 181
  (Cons UInt8 182
  (Cons UInt8 183
  (Cons UInt8 184
  (Cons UInt8 185
  (Cons UInt8 186
  (Cons UInt8 187
  (Cons UInt8 188
  (Cons UInt8 189
  (Cons UInt8 190
  (Cons UInt8 191
  (Nil UInt8)))))))))))))))))

const row_12 : List UInt8 =
  (Cons UInt8 192
  (Cons UInt8 193
  (Cons UInt8 194
  (Cons UInt8 195
  (Cons UInt8 196
  (Cons UInt8 197
  (Cons UInt8 198
  (Cons UInt8 199
  (Cons UInt8 200
  (Cons UInt8 201
  (Cons UInt8 202
  (Cons UInt8 203
  (Cons UInt8 204
  (Cons UInt8 205
  (Cons UInt8 206
  (Cons UInt8 207
  (Nil UInt8)))))))))))))))))

const row_13 : List UInt8 =
  (Cons UInt8 208
  (Cons UInt8 209
  (Cons UInt8 210
  (Cons UInt8 211
  (Cons UInt8 212
  (Cons UInt8 213
  (Cons UInt8 214
  (Cons UInt8 215
  (Cons UInt8 216
  (Cons UInt8 217
  (Cons UInt8 218
  (Cons UInt8 219
  (Cons UInt8 220
  (Cons UInt8 221
  (Cons UInt8 222
  (Cons UInt8 223
  (Nil UInt8)))))))))))))))))

const row_14 : List UInt8 =
  (Cons UInt8 224
  (Cons UInt8 225
  (Cons UInt8 226
  (Cons UInt8 227
  (Cons UInt8 228
  (Cons UInt8 229
  (Cons UInt8 230
  (Cons UInt8 231
  (Cons UInt8 232
  (Cons UInt8 233
  (Cons UInt8 234
  (Cons UInt8 235
  (Cons UInt8 236
  (Cons UInt8 237
  (Cons UInt8 238
  (Cons UInt8 239
  (Nil UInt8)))))))))))))))))

const row_15 : List UInt8 =
  (Cons UInt8 240
  (Cons UInt8 241
  (Cons UInt8 242
  (Cons UInt8 243
  (Cons UInt8 244
  (Cons UInt8 245
  (Cons UInt8 246
  (Cons UInt8 247
  (Cons UInt8 248
  (Cons UInt8 249
  (Cons UInt8 250
  (Cons UInt8 251
  (Cons UInt8 252
  (Cons UInt8 253
  (Cons UInt8 254
  (Cons UInt8 255
  (Nil UInt8)))))))))))))))))
```

## Using it

A theorem about a list of unknown octets asks for `all_octets is_octet xs`. The
premise can be met: for known octets the kernel computes it.

```ken example
const some_octets : List UInt8 = Cons UInt8 0 (Cons UInt8 200 (Cons UInt8 255 (Nil UInt8)))

theorem some_are_octets : IsTrue (all_octets is_octet some_octets) = Proved
```

## Laws & proofs

`holds_for_an_octet` is the step from the 256 cases to an unknown octet. Its
premise `each` is a computation, so `Proved` is enough if the claim is true.

```ken
-- What holds for each of the 256 octets, one by one, holds for an octet that is one of them.

pub theorem holds_for_an_octet
      (fits : UInt8 → Bool)
      (x : UInt8)
      (each : IsTrue (all_octets fits every_octet))
      (known : IsTrue (is_octet x))
    : IsTrue (fits x) =
  holds_for_one_of fits x every_octet each known
```

`holds_for_one_of` says the same for any list of octets.

```ken
pub theorem holds_for_one_of
      (fits : UInt8 → Bool) (x : UInt8) (octets : List UInt8)
    : IsTrue (all_octets fits octets)
      → IsTrue (contains UInt8 DecEq_instance_UInt8 x octets)
      → IsTrue (fits x) =
  match octets {
    Nil ↦ λ_ found. absurd found;
    Cons first rest ↦
      λall found.
        first_or_later
          fits
          x
          first
          rest
          ((proof left for bool_and) (fits first) (all_octets fits rest) all)
          (holds_for_one_of
            fits
            x
            rest
            ((proof right for bool_and) (fits first) (all_octets fits rest) all))
          (uint8_deceq_eq x first)
          Refl
          found
  }

fn here_or_later (here : Bool) (later : Bool) : Bool =
  match here {
    True ↦ True;
    False ↦ later
  }

theorem first_or_later
      (fits : UInt8 → Bool)
      (x : UInt8)
      (first : UInt8)
      (rest : List UInt8)
      (here : IsTrue (fits first))
      (later : IsTrue (contains UInt8 DecEq_instance_UInt8 x rest) → IsTrue (fits x))
      (same : Bool)
    : Equal Bool (uint8_deceq_eq x first) same
      → IsTrue (here_or_later same (contains UInt8 DecEq_instance_UInt8 x rest))
      → IsTrue (fits x) =
  match same {
    True ↦
      λis_same _.
        trans
          Bool
          (fits x)
          (fits first)
          True
          (cong UInt8 Bool x first fits (uint8_deceq_sound x first is_same))
          here;
    False ↦ λ_ found. later found
  }
```

Three laws are about the test for a list. It holds for two lists that are joined
if it holds for both, and then it holds for each of them. A test that lets more
octets pass holds wherever a narrower one does.

```ken
pub proof joined for all_octets
      (fits : UInt8 → Bool) (some : List UInt8) (others : List UInt8)
    : IsTrue (all_octets fits some)
      → IsTrue (all_octets fits others)
      → IsTrue (all_octets fits (list_append UInt8 some others)) =
  match some {
    Nil ↦ λ_ second. second;
    Cons x rest ↦
      λfirst second.
        and_true
          (fits x)
          (all_octets fits (list_append UInt8 rest others))
          ((proof left for bool_and) (fits x) (all_octets fits rest) first)
          (all_octets::joined
            fits
            rest
            others
            ((proof right for bool_and) (fits x) (all_octets fits rest) first)
            second)
  }

pub proof parts for all_octets
      (fits : UInt8 → Bool) (some : List UInt8) (others : List UInt8)
    : IsTrue (all_octets fits (list_append UInt8 some others))
      → IsTrue (bool_and (all_octets fits some) (all_octets fits others)) =
  match some {
    Nil ↦ λall. all;
    Cons x rest ↦
      λall.
        let later =
          all_octets::parts
            fits
            rest
            others
            ((proof right for bool_and)
              (fits x)
              (all_octets fits (list_append UInt8 rest others))
              all)
        in
          and_true
            (bool_and (fits x) (all_octets fits rest))
            (all_octets fits others)
            (and_true
              (fits x)
              (all_octets fits rest)
              ((proof left for bool_and)
                (fits x)
                (all_octets fits (list_append UInt8 rest others))
                all)
              ((proof left for bool_and) (all_octets fits rest) (all_octets fits others) later))
            ((proof right for bool_and) (all_octets fits rest) (all_octets fits others) later)
  }

pub proof wider for all_octets
      (some : UInt8 → Bool)
      (more : UInt8 → Bool)
      (each : (x : UInt8) → IsTrue (some x) → IsTrue (more x))
      (octets : List UInt8)
    : IsTrue (all_octets some octets) → IsTrue (all_octets more octets) =
  match octets {
    Nil ↦ λ_. Proved;
    Cons x rest ↦
      λall.
        and_true
          (more x)
          (all_octets more rest)
          (each x ((proof left for bool_and) (some x) (all_octets some rest) all))
          (all_octets::wider
            some
            more
            each
            rest
            ((proof right for bool_and) (some x) (all_octets some rest) all))
  }
```

## Design notes

**Literals, 16 in a row.** A list that is counted up would be shorter. But then
the kernel computes a sum for each octet, and again for every later one. With
literals a claim about all 256 octets takes it no time that can be measured.

**A premise, and not a fact in the trusted base.** That every octet has a number
from 0 to 255 is true of the machine's octets, and the kernel does not say so. A
theorem that needs it shows that to its reader.

**The premise for all 256.** `all_octets is_octet every_octet` is true, but the
kernel compares each octet with all that stand before it in the list, which
takes 50 s. So only three octets are in the example.

## References

- Spec [`16-observational.md`](../../../../spec/10-kernel/16-observational.md)
  §2.2: what the kernel computes for literals of `UInt8`.

## Trust & derivation

The package adds no postulate and no primitive, so its `trusted_base()` delta is
empty. `holds_for_one_of` rests on `uint8_deceq_sound`, by which two octets that
compare equal are equal. The public names are `every_octet`, `is_octet`,
`all_octets`, the two theorems and the laws `all_octets::{joined, parts, wider}`.
The consumers are [`Data.Text.Visible`](../Text/Visible.ken.md) and
`examples/cat`.
