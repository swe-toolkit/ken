# `Data.Binary.OctetTable` — the values of a function for every octet

`octet_table` asks a function on octets once for each of the 256 octets and
keeps the answers. `octet_value` then finds the answer for an octet in eight
comparisons, however costly the function is. Its law `agrees` states that it is
the function's own answer.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

A tool that treats each octet of its input by itself often asks a question whose
cost grows with its options: is this octet in that set, or what does it become?
There are only 256 octets, so a program that reads more than a few of them does
better to ask each question once, before it reads.

## 2. Definition

The constructors stay private: a table comes from `octet_table` only. A leaf
holds one octet and the function's value for it. An inner node holds the first
octet of its upper half as a number.

`octet_value` takes the function again, beside the table that was made from it.

```ken
import Core.Classes.LawfulClasses (uint8_deceq_eq, uint8_deceq_sound)

import Core.Logic.Transport (cong)

pub data OctetTable (t : Type) : Type where {
  OneOctet : UInt8 → t → OctetTable t;
  Halves : Int → OctetTable t → OctetTable t → OctetTable t
}

pub fn octet_table (t : Type) (f : UInt8 → t) : OctetTable t = table_from t f halves 0

pub fn octet_value (t : Type) (f : UInt8 → t) (table : OctetTable t) (octet : UInt8) : t =
  value_in t f octet (leaf_at t (uint8_to_int octet) table)
```

`table_from` halves the 256 octets eight times.

```ken
const halves : List Int =
  Cons Int 128
  (Cons Int 64
  (Cons Int 32
  (Cons Int 16
  (Cons Int 8
  (Cons Int 4
  (Cons Int 2
  (Cons Int 1
  (Nil Int))))))))

fn table_from (t : Type) (f : UInt8 → t) (sizes : List Int) (low : Int) : OctetTable t =
  match sizes {
    Nil ↦ OneOctet t (int_to_uint8_raw low) (f (int_to_uint8_raw low));
    Cons half finer ↦
      Halves
        t
        (add_int low half)
        (table_from t f finer low)
        (table_from t f finer (add_int low half))
  }

-- The recursion answers a table, not a `t`: the native build refuses a recursive
-- function that answers a type parameter.
fn leaf_at (t : Type) (number : Int) (table : OctetTable t) : OctetTable t =
  match table {
    OneOctet _ _ ↦ table;
    Halves middle below above ↦
      match leq_int middle number {
        True ↦ leaf_at t number above;
        False ↦ leaf_at t number below
      }
  }
```

The leaf that is reached holds the octet that was asked for. `value_in` compares
the two all the same, and would ask `f` if they differed. That never happens in
a table of `octet_table`. It is there for the law, which then needs no
arithmetic on `Int`.

```ken
fn value_in (t : Type) (f : UInt8 → t) (octet : UInt8) (leaf : OctetTable t) : t =
  match leaf {
    OneOctet held value ↦ held_or t f octet value (uint8_deceq_eq held octet);
    Halves _ _ _ ↦ f octet
  }

fn held_or (t : Type) (f : UInt8 → t) (octet : UInt8) (value : t) (same : Bool) : t =
  match same {
    True ↦ value;
    False ↦ f octet
  }
```

## 3. Using it

Build the table once, before the loop, and pass it on with the function that it
was made from.

```ken example
fn octet_table_example_all
      (f : UInt8 → UInt8) (table : OctetTable UInt8) (octets : List UInt8)
    : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons first rest ↦
      Cons UInt8 (octet_value UInt8 f table first) (octet_table_example_all f table rest)
  }

fn octet_table_example (f : UInt8 → UInt8) (text : Bytes) : Bytes =
  list_to_bytes (octet_table_example_all f (octet_table UInt8 f) (bytes_to_list text))
```

## 4. Laws & proofs

`agrees` is about a table that `octet_table` made from the same function. The
proof goes down the tree with the look-up. Whichever half the comparison picks,
the claim holds for both. So nothing has to be known about the numbers. At the
leaf, either the octets are the same or `f` was asked.

```ken
pub proof agrees for octet_value
      (t : Type) (f : UInt8 → t) (octet : UInt8)
    : Equal t (octet_value t f (octet_table t f) octet) (f octet) =
  leaf_agrees t f octet (uint8_to_int octet) halves 0

theorem leaf_agrees
      (t : Type) (f : UInt8 → t) (octet : UInt8) (number : Int) (sizes : List Int) (low : Int)
    : Equal t (value_in t f octet (leaf_at t number (table_from t f sizes low))) (f octet) =
  match sizes {
    Nil ↦
      held_agrees
        t
        f
        octet
        (int_to_uint8_raw low)
        (uint8_deceq_eq (int_to_uint8_raw low) octet)
        Refl;
    Cons half finer ↦
      either_agrees
        t
        f
        octet
        number
        (table_from t f finer low)
        (table_from t f finer (add_int low half))
        (leq_int (add_int low half) number)
        (leaf_agrees t f octet number finer low)
        (leaf_agrees t f octet number finer (add_int low half))
  }

theorem held_agrees
      (t : Type) (f : UInt8 → t) (octet : UInt8) (held : UInt8) (same : Bool)
    : Equal Bool (uint8_deceq_eq held octet) same
      → Equal t (held_or t f octet (f held) same) (f octet) =
  match same {
    True ↦ λis_same. cong UInt8 t held octet f (uint8_deceq_sound held octet is_same);
    False ↦ λ_. Refl
  }

-- The value in the half that a comparison picks.
fn value_in_half
      (t : Type)
      (f : UInt8 → t)
      (octet : UInt8)
      (number : Int)
      (below : OctetTable t)
      (above : OctetTable t)
      (upper : Bool)
    : t =
  value_in
    t
    f
    octet
    (match upper {
      True ↦ leaf_at t number above;
      False ↦ leaf_at t number below
    })

theorem either_agrees
      (t : Type)
      (f : UInt8 → t)
      (octet : UInt8)
      (number : Int)
      (below : OctetTable t)
      (above : OctetTable t)
      (upper : Bool)
      (in_below : Equal t (value_in t f octet (leaf_at t number below)) (f octet))
      (in_above : Equal t (value_in t f octet (leaf_at t number above)) (f octet))
    : Equal t (value_in_half t f octet number below above upper) (f octet) =
  match upper {
    True ↦ in_above;
    False ↦ in_below
  }
```

## 5. Design notes

**The law does not say that `f` is not asked.** A look-up that always asked `f`
would obey it too. That a look-up costs the same for a cheap and a costly
function is measured: `examples/tr` states the times.

**A table can be used with the wrong function.** The type does not name the
function, so nothing refuses `octet_value t g (octet_table t f)`, and the law
does not speak of it. A type with the function as a parameter, where each leaf
holds the proof of its value, would refuse that, and its law would hold for
every table. With it the native build refuses `tr`:
`a closure cannot cross the boundary`.

**The function is given again at each look-up.** A table that kept its function
would hold a closure in a constructor's field, which the native build refuses
with the same words.

**A tree, not `Bytes`.** `bytes_at` finds an octet in one step, but the catalog
has no law for it, and a table in `Bytes` could hold octets only.

## 6. References

- [Lookup table](https://en.wikipedia.org/wiki/Lookup_table) — Wikipedia;
  orientation to the idea.
- [`Core.Classes.LawfulClasses`](../../Core/Classes/LawfulClasses.ken.md)
  provides `uint8_deceq_eq` and its law `uint8_deceq_sound`.

## 7. Trust & derivation

The package adds no postulate and no primitive, so its `trusted_base()` delta is
empty. `OctetTable`, `octet_table`, `octet_value` and the law `agrees` are
public, and everything else is private. The proof rests on `uint8_deceq_sound`
and `cong`. Its consumer is `examples/tr`.
