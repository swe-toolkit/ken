# Decimal digits as octets

`Data.Text.Digits` says which octets are the digits `0` to `9`, and whether a text
has nothing else or begins with one.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A reader of numbers asks whether an octet is a digit, and so do a printer that
states what it prints, an order of file names, and a reader of format strings.
The question is the same for all of them, so it has one answer here.

## Definition

An octet is a digit if its code is from 48 to 57, which is `0` to `9` in ASCII. An
empty text has only digits, and begins with none.

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_and)

pub fn is_digit (octet : UInt8) : Bool =
  bool_and (leq_int 48 (uint8_to_int octet)) (leq_int (uint8_to_int octet) 57)

pub fn all_digits (text : List UInt8) : Bool =
  match text {
    Nil ↦ True;
    Cons first rest ↦ bool_and (is_digit first) (all_digits rest)
  }

pub fn starts_with_digit (text : List UInt8) : Bool =
  match text {
    Nil ↦ False;
    Cons first _ ↦ is_digit first
  }
```

## Using it

A word is a number without a sign if it has a digit and nothing else:

```ken example
fn is_number (word : List UInt8) : Bool = bool_and (starts_with_digit word) (all_digits word)
```

## Laws & proofs

The first and the last digit are digits, and the octets beside them, `/` and `:`,
are not.

```ken
const slash : UInt8 = 47

const digit_0 : UInt8 = 48

const digit_9 : UInt8 = 57

const colon : UInt8 = 58

pub proof first for is_digit : IsTrue (is_digit digit_0) = Proved

pub proof last for is_digit : IsTrue (is_digit digit_9) = Proved

pub proof below for is_digit : Equal Bool (is_digit slash) False = Proved

pub proof above for is_digit : Equal Bool (is_digit colon) False = Proved
```

## Design notes

**Octets, not characters.** `is_decimal` of
[`Capability.Parsing.Numeric`](../../Capability/Parsing/Numeric.ken.md) asks the
same of a `Char`. An argument or a file is octets, and need not be UTF-8.

**A page of its own.** The blank test of [`Data.Text.Lines`](Lines.ken.md) is
about octets too, but that package rests on named facts about `Bytes`. Who only
asks for digits does not have to load them.

## References

- [`isdigit`](https://pubs.opengroup.org/onlinepubs/9799919799/functions/isdigit.html)
  in the Open Group Base Specifications: the ten digits, in every locale.

## Trust & derivation

The functions use the prelude's `uint8_to_int` and `leq_int`, and `bool_and`. The
package adds no postulate and no primitive, so its `trusted_base()` delta is
empty. The public names are `is_digit`, `all_digits`, `starts_with_digit` and the
laws `is_digit::{above, below, first, last}`. The consumers are
[`CountText`](CountText.ken.md), [`PercentTemplate`](PercentTemplate.ken.md),
[`PrintfFormat`](PrintfFormat.ken.md), [`TabStops`](TabStops.ken.md),
[`VersionOrder`](VersionOrder.ken.md),
[`Capability.Parsing.Numeric`](../../Capability/Parsing/Numeric.ken.md),
`examples/date`, `examples/numfmt`, `examples/pr`, `examples/seq`, `examples/tail`,
`examples/touch` and `examples/truncate`.
