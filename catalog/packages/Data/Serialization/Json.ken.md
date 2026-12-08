# `Json` — JSON values with exact-integer and binary64 numbers

`Json` is the ordinary six-constructor JSON value model. A number is either an
exact integer or a binary64 float, tagged by `JsonNumeric`. Arrays and objects
preserve their source order as lists.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

A JSON codec needs a value carrier that represents every structural case
directly. `Json` keeps null, Boolean, number, string, array, and object values
distinct, so encoders and decoders can cover them by ordinary structural
recursion.

JSON numbers need two representations. An integer such as
`9007199254740993` must stay exact, although no binary64 float holds it. A
fraction such as `2.5` needs a float. `JsonNumeric` keeps both, and says which
one a value is.

## 2. Definition

A number's payload is a `JsonNumeric`: `JsonInt` holds an arbitrary-precision
`Int`, and `JsonFloat` holds a binary64 `Float` exactly as supplied. Nothing
converts or normalizes between the two cases, even when a float has an integral
value. Arrays contain JSON values directly. Objects are ordered lists of
string/value pairs, and repeated keys are kept in order. The token codec
preserves them (spec 71 §1.2); duplicate-key rejection is deferred (§1.4).

```ken
import Core.Logic.Conjunction (And, and_intro)

import Data.Collections.Derived (length)

import Data.Numeric.Nat.Order (lt_nat)

import Core.Logic.Transport (cong, sym)

import Capability.Parsing.Cursor
  (CursorOps,
    MkCursorOps,
    CursorPeekHasRemaining,
    CursorAdvanceProgress,
    CursorEndValid,
    CursorLaws)

pub data JsonNumeric : Type where {
  JsonInt : Int → JsonNumeric;
  JsonFloat : Float → JsonNumeric
}

export JsonInt, JsonFloat

data Json : Type where {
  JsonNull : Json;
  JsonBool : Bool → Json;
  JsonNumber : JsonNumeric → Json;
  JsonString : String → Json;
  JsonArray : List Json → Json;
  JsonObject : List (Pair String Json) → Json
}

export Json, JsonNull, JsonBool, JsonNumber, JsonString, JsonArray, JsonObject

fn json_nat_add (left : Nat) (right : Nat) : Nat =
  match left {
    Zero ↦ right;
    Suc rest ↦ Suc (json_nat_add rest right)
  }

fn json_size (value : Json) : Nat =
  match value {
    JsonNull ↦ Suc Zero;
    JsonBool flag ↦ Suc Zero;
    JsonNumber number ↦ Suc Zero;
    JsonString string ↦ Suc Zero;
    JsonArray values ↦
      Suc
        (match values {
          Nil ↦ Zero;
          Cons child rest ↦
            json_nat_add (recursive result for child) (recursive result for rest)
        });
    JsonObject members ↦
      Suc
        (match members {
          Nil ↦ Zero;
          Cons member rest ↦
            json_nat_add (recursive result for member) (recursive result for rest)
        })
  }

fn char_cursor_remaining (cur : List Char) : Nat = length Char cur

fn char_cursor_peek (cur : List Char) : Option Char =
  match cur {
    Nil ↦ None Char;
    Cons head tail ↦ Some Char head
  }

fn char_cursor_advance (cur : List Char) : List Char =
  match cur {
    Nil ↦ Nil Char;
    Cons head tail ↦ tail
  }

fn char_cursor_locate (cur : List Char) : Nat = char_cursor_remaining cur

pub const char_cursor_ops : CursorOps (List Char) Char Nat =
  MkCursorOps
    (List Char)
    Char
    Nat
    char_cursor_remaining
    char_cursor_peek
    char_cursor_advance
    char_cursor_locate
```

## 3. Using it

`JsonNull` is null. `JsonBool`, `JsonNumber`, and `JsonString` introduce the
three scalar leaves. A number is written with its tag: `JsonNumber (JsonInt n)`
for an exact integer, or `JsonNumber (JsonFloat x)` for a binary64 value.
`JsonArray` introduces a `List Json`, while `JsonObject` introduces a
`List (Pair String Json)`. The private `json_size` fold counts each JSON
constructor in a value; object keys are metadata rather than JSON child values.
Its object branch consumes the recursive result associated with each whole
member, preserving the `Pair String Json` carrier without projecting a second
recursive call from it.

This checked example counts five JSON nodes: the object, its nested array, and
three scalar leaves. Object keys do not contribute to the count. The nine
private size contracts are also checked here, inside their defining module.

```ken example
const json_example_nested_structure_size : Nat =
  json_size
    (JsonObject
      (Cons
        (Pair String Json)
        (mk_pair
          String
          Json
          "array"
          (JsonArray (Cons Json JsonNull (Cons Json (JsonBool True) (Nil Json)))))
        (Cons
          (Pair String Json)
          (mk_pair String Json "leaf" (JsonString "x"))
          (Nil (Pair String Json)))))

theorem json_example_contract_json_nat_add_right_suc
      (m : Nat) (n : Nat)
    : Equal Nat (json_nat_add m (Suc n)) (Suc (json_nat_add m n)) =
  json_nat_add_right_suc m n

theorem json_example_contract_json_size_null : Equal Nat (json_size JsonNull) (Suc Zero) =
  json_size_null

theorem json_example_contract_json_size_bool
      (flag : Bool)
    : Equal Nat (json_size (JsonBool flag)) (Suc Zero) =
  json_size_bool flag

theorem json_example_contract_json_size_number
      (number : JsonNumeric)
    : Equal Nat (json_size (JsonNumber number)) (Suc Zero) =
  json_size_number number

theorem json_example_contract_json_size_string
      (text : String)
    : Equal Nat (json_size (JsonString text)) (Suc Zero) =
  json_size_string text

theorem json_example_contract_json_size_array_nil
    : Equal Nat (json_size (JsonArray (Nil Json))) (Suc Zero) =
  json_size_array_nil

theorem json_example_contract_json_size_array_cons
      (child : Json) (rest : List Json)
    : Equal Nat
        (json_size (JsonArray (Cons Json child rest)))
        (json_nat_add (json_size child) (json_size (JsonArray rest))) =
  json_size_array_cons child rest

theorem json_example_contract_json_size_object_nil
    : Equal Nat (json_size (JsonObject (Nil (Pair String Json)))) (Suc Zero) =
  json_size_object_nil

theorem json_example_contract_json_size_object_cons
      (key : String) (value : Json) (rest : List (Pair String Json))
    : Equal Nat
        (json_size (JsonObject (Cons (Pair String Json) (mk_pair String Json key value) rest)))
        (json_nat_add (json_size value) (json_size (JsonObject rest))) =
  json_size_object_cons key value rest
```

The character cursor treats the unconsumed suffix as its carrier. Its location
is the remaining character count, so a parser can report the exact suffix
position without routing the proof-bearing core through a byte cursor.

## 4. Laws & proofs

The four scalar constructors each have size one, as do empty arrays and
objects. A successor on the right of `json_nat_add` can move outside the sum:
induction on its left argument proves this because addition recurses there.
For either non-empty collection, the tail's child sum is one less than the
size of the collection containing it. The successor law relates that child
sum to the size of the complete tail, including its collection constructor.
The object equation counts the member's JSON value, not its string key.

```ken
theorem json_nat_add_right_suc
      (m : Nat) (n : Nat)
    : Equal Nat (json_nat_add m (Suc n)) (Suc (json_nat_add m n)) =
  match m {
    Zero ↦ Refl;
    Suc rest ↦
      cong
        Nat
        Nat
        (json_nat_add rest (Suc n))
        (Suc (json_nat_add rest n))
        Suc
        (json_nat_add_right_suc rest n)
  }

theorem json_size_null : Equal Nat (json_size JsonNull) (Suc Zero) = Proved

theorem json_size_bool (flag : Bool) : Equal Nat (json_size (JsonBool flag)) (Suc Zero) = Proved

theorem json_size_number
      (number : JsonNumeric)
    : Equal Nat (json_size (JsonNumber number)) (Suc Zero) =
  Proved

theorem json_size_string (text : String) : Equal Nat (json_size (JsonString text)) (Suc Zero) =
  Proved

theorem json_size_array_nil : Equal Nat (json_size (JsonArray (Nil Json))) (Suc Zero) = Proved

theorem json_size_object_nil
    : Equal Nat (json_size (JsonObject (Nil (Pair String Json)))) (Suc Zero) =
  Proved

theorem json_size_array_cons
      (child : Json) (rest : List Json)
    : Equal Nat
        (json_size (JsonArray (Cons Json child rest)))
        (json_nat_add (json_size child) (json_size (JsonArray rest))) =
  let rest_children_size =
    match json_size (JsonArray rest) {
      Zero ↦ Zero;
      Suc children_size ↦ children_size
    }
  in
    sym
      Nat
      (json_nat_add (json_size child) (json_size (JsonArray rest)))
      (json_size (JsonArray (Cons Json child rest)))
      (json_nat_add_right_suc (json_size child) rest_children_size)

theorem json_size_object_cons
      (key : String) (value : Json) (rest : List (Pair String Json))
    : Equal Nat
        (json_size (JsonObject (Cons (Pair String Json) (mk_pair String Json key value) rest)))
        (json_nat_add (json_size value) (json_size (JsonObject rest))) =
  let rest_children_size =
    match json_size (JsonObject rest) {
      Zero ↦ Zero;
      Suc children_size ↦ children_size
    }
  in
    sym
      Nat
      (json_nat_add (json_size value) (json_size (JsonObject rest)))
      (json_size (JsonObject (Cons (Pair String Json) (mk_pair String Json key value) rest)))
      (json_nat_add_right_suc (json_size value) rest_children_size)
```

The cursor laws follow by case analysis on the unconsumed list and the
checked `lt_nat::self_suc` proof from `Data.Numeric.Nat.Order`. A successful
peek exposes a `Cons`; advancing that branch removes exactly one constructor.
The empty branch is the only one with zero remaining input.

```ken
pub theorem char_cursor_peek_has_remaining
    : CursorPeekHasRemaining (List Char) Char Nat char_cursor_ops =
  λcur.
    match cur {
      Nil ↦ λvalue. λpeeked. absurd peeked;
      Cons head tail ↦ λvalue. λpeeked. Proved
    }

pub theorem char_cursor_advance_progress
    : CursorAdvanceProgress (List Char) Char Nat char_cursor_ops =
  λcur.
    match cur {
      Nil ↦ λvalue. λpeeked. absurd peeked;
      Cons head tail ↦ λvalue. λpeeked. (proof self_suc for lt_nat) (char_cursor_remaining tail)
    }

pub theorem char_cursor_end_valid : CursorEndValid (List Char) Char Nat char_cursor_ops =
  λcur.
    match cur {
      Nil ↦ λempty. Proved;
      Cons head tail ↦ λempty. absurd empty
    }

pub theorem char_cursor_laws : CursorLaws (List Char) Char Nat char_cursor_ops =
  and_intro
    (CursorPeekHasRemaining (List Char) Char Nat char_cursor_ops)
    (And
      (CursorAdvanceProgress (List Char) Char Nat char_cursor_ops)
      (CursorEndValid (List Char) Char Nat char_cursor_ops))
    char_cursor_peek_has_remaining
    (and_intro
      (CursorAdvanceProgress (List Char) Char Nat char_cursor_ops)
      (CursorEndValid (List Char) Char Nat char_cursor_ops)
      char_cursor_advance_progress
      char_cursor_end_valid)
```

## 5. Design notes

**The representation is the ordinary nested inductive.** Arrays and objects
contain recursive `Json` values through the strictly positive `List` and
`Pair` paths. There is no finite-function, flattened, Church-encoded, or
postulated substitute.

**Numbers are one tagged payload, not two `Json` constructors.** `JsonNumber`
stores a `JsonNumeric`, so every JSON number is still one case of `Json`. A
token or text layer handles that case once and copies the whole payload.
`JsonInt` keeps integers exact beyond binary64's range of exact integers, and
`JsonFloat` keeps fractions. The two tags never coincide:
`JsonInt 9007199254740992` and a `JsonFloat` holding the same value are
different payloads.

**A `JsonFloat` is not checked for finiteness.** The carrier stores any
binary64, including negative zero, infinities and NaNs. JSON text has no
spelling for a non-finite number, so refusing one belongs to the layer that
renders or parses text, not to this carrier.

**Objects preserve order and duplicates structurally.** The carrier can
represent any ordered member list. Token decoding preserves repeated keys;
duplicate-key rejection is deferred to a separate layer.

**The structural size fold follows the carrier.** Array elements and object
members are traversed without flattening or projection-based self-calls. The
member-associated recursive result is the checked evidence for the JSON value
nested in that member's `Pair`.

## 6. References

- **RFC 8259, The JavaScript Object Notation Data Interchange Format** — the
  external syntax and six value categories represented by this carrier.
- **Ken nested inductives** — `spec/10-kernel/14-inductive.md` §8.5, which
  admits recursive occurrences through checked strictly positive parameter
  paths.

## 7. Trust & derivation

**Public API (stable names):** `JsonNumeric`, `JsonInt`, `JsonFloat`, `Json`,
`JsonNull`, `JsonBool`, `JsonNumber`, `JsonString`, `JsonArray`, `JsonObject`,
`char_cursor_ops`, and the
`char_cursor_peek_has_remaining`, `char_cursor_advance_progress`,
`char_cursor_end_valid`, and `char_cursor_laws` proofs.

**Source map:**

| Reader task | Section |
|---|---|
| Inspect the carrier | [§2](#2-definition) |
| Inspect the character cursor | [§2](#2-definition) |
| Inspect the structural fold | [§2](#2-definition) |
| Review its laws | [§4](#4-laws--proofs) |
| Understand the number domain | [§5](#5-design-notes) |
| Locate later codec work | [§3](#3-using-it) |

**Derivation path from built-ins.** `JsonNumeric` is a two-case inductive over
the built-in `Int` and `Float` types. `Json` is an ordinary strictly positive
inductive assembled from `JsonNumeric` and the built-in `Bool`, `String`,
`List`, and `Pair` types. Its recursive occurrences follow `List`'s checked positive
parameter and the transparent non-dependent `Pair`/Sigma structure. The private
size fold consumes the checked recursive result at each such occurrence. The
cursor dictionary and its laws instantiate the carrier-neutral parsing
abstraction using transparent structural recursion on `List Char`.

**`trusted_base()` delta: zero.** This file declares no primitive, opaque
constant, postulate, or `Axiom`; both inductives are checked by ordinary
inductive admission. `Float` is the existing built-in type; this file uses no
float operation or conversion.

**Validation evidence.** A raw package check resolves the complete dependency
closure from this source's declared imports. Focused acceptance resolves the
`Json` and `JsonNumeric` families with every constructor's field shape, the
cursor dictionary, and all four cursor proofs
as registered kernel globals; independently checks the nine private size and
addition theorems against their exact generic propositions; checks concrete
cursor behavior; and evaluates the structural fold over nested arrays and
objects. The checked size equations cover every JSON constructor, while the
nested example also exercises array and object recursion at a concrete value.
