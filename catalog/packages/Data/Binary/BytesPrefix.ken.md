# `Data.Binary.BytesPrefix` — whether a byte string begins with another

`starts_with start text` tells whether `text` begins with `start`. Its laws
`sound` and `complete` say that this is so exactly if the first octets of
`text`, as many as `start` has, are `start`.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

A tool that lets its user shorten a word asks whether the word begins with what was
typed. So does one that looks for a name with a certain start. The test is small, and
many pages had a copy of it.

## 2. Definition

Only the start of `text` is cut off and compared, so the length of the rest does not
matter.

```ken
import Core.Classes.LawfulClasses (IsTrue, bytes_deceq_eq)

import Core.Logic.Transport (cong, trans)

pub fn starts_with (start : Bytes) (text : Bytes) : Bool =
  is_cut start (first_octets (bytes_length start) text)

-- `None` if the text is shorter.

pub fn first_octets (count : Int) (text : Bytes) : Option Bytes = bytes_slice text 0 count

-- `cut` is `None` if `text` is shorter than `start`.
fn is_cut (start : Bytes) (cut : Option Bytes) : Bool =
  match cut {
    None ↦ False;
    Some first ↦ bytes_deceq_eq first start
  }
```

## 3. Using it

Every text begins with the empty one, and with itself. `start` comes first, so that a
list of words can be searched with `starts_with typed`.

```ken example
fn means_always (typed : Bytes) : Bool = starts_with typed b"always"
```

## 4. Laws & proofs

```ken
pub proof sound for starts_with
      (start : Bytes) (text : Bytes) (holds : IsTrue (starts_with start text))
    : Equal (Option Bytes) (first_octets (bytes_length start) text) (Some Bytes start) =
  cut_is_start start (first_octets (bytes_length start) text) holds

theorem cut_is_start
      (start : Bytes) (cut : Option Bytes)
    : IsTrue (is_cut start cut) → Equal (Option Bytes) cut (Some Bytes start) =
  match cut {
    None ↦ λholds. absurd holds;
    Some first ↦
      λholds.
        cong
          Bytes
          (Option Bytes)
          first
          start
          (Some Bytes)
          ((proof sound for bytes_deceq_eq) first start holds)
  }

pub proof complete for starts_with
      (start : Bytes)
      (text : Bytes)
      (begins : Equal
        (Option Bytes)
        (first_octets (bytes_length start) text)
        (Some Bytes start))
    : IsTrue (starts_with start text) =
  trans
    Bool
    (starts_with start text)
    (is_cut start (Some Bytes start))
    True
    (cong
      (Option Bytes)
      Bool
      (first_octets (bytes_length start) text)
      (Some Bytes start)
      (is_cut start)
      begins)
    ((proof complete for bytes_deceq_eq) start start Refl)
```

## 5. Design notes

The laws speak of `first_octets`, which is the primitive `bytes_slice`, and not
of the lists of octets. No fact about what `bytes_slice` gives is assumed in the
catalog so far, and a law about lists would need one.

To test the lists instead would need no such fact. But a list of a long text
takes far more memory than the text, and only its start is looked at.

## 6. References

None.

## 7. Trust & derivation

The module declares no axiom and no primitive. The laws use those of
`bytes_deceq_eq` from
[`Core.Classes.LawfulClasses`](../../Core/Classes/LawfulClasses.ken.md).

**Consumers.**
[`Capability.Process.Options`](../../Capability/Process/Options.ken.md),
[`Capability.Process.Word`](../../Capability/Process/Word.ken.md),
[`Data.Text.ShellPattern`](../Text/ShellPattern.ken.md), `examples/date`,
`examples/ls`, `examples/seq`, `examples/sort`, `examples/tail`,
`examples/touch` and `examples/wc`.
