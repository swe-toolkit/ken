# The order of versions

`Data.Text.VersionOrder` puts names that hold numbers in the order in which a
reader expects them: `file2.txt` before `file10.txt`, and `b-2.0~rc1` before
`b-2.0`. It is the order of `sort -V` and `ls -v` in GNU coreutils for the C
locale. It is proved to be total and transitive.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The order of octets puts `file10.txt` before `file2.txt`, since `1` comes before
`2`. Releases, chapters and log files are numbered, so tools that list or sort
them offer an order that takes a run of digits as one number.

## Definition

A name is read into a list of numbers once, by `version_key`. Two names compare
as their lists do, number by number, where a list that ends comes before one
that goes on. A sort that keeps the key beside the name reads each name only
once.

```ken
import Core.Classes.LawfulClasses
  (IsTrue, Ord, Ord_instance_Int, Ord_instance_List, bool_and, bool_or)

import Data.Collections.Derived (list_append)

pub fn version_leq (x : Bytes) (y : Bytes) : Bool =
  version_key_leq (version_key x) (version_key y)

pub fn version_key_leq (x : List Int) (y : List Int) : Bool =
  (Ord_instance_List Int Ord_instance_Int).leq x y
```

The first number is the rank of the name. The empty name is first, then `.` and
`..`, then the other names that begin with a dot, and then all others. In the
last two ranks come the numbers of the [stem](#the-stem), and then those of the
whole name, which decide between two names with equivalent stems.

```ken
pub fn version_key (name : Bytes) : List Int =
  match name {
    b"" ↦ Cons Int 0 (Nil Int);
    b"." ↦ Cons Int 1 (Nil Int);
    b".." ↦ Cons Int 2 (Nil Int);
    _ ↦ ranked_key (bytes_to_list name)
  }

fn ranked_key (name : List UInt8) : List Int =
  match name {
    Nil ↦ Nil Int;
    Cons first rest ↦
      match first {
        46 ↦
          Cons
            Int
            3
            (list_append Int (text_key (Cons UInt8 first (stem rest))) (text_key name));
        _ ↦ Cons Int 4 (list_append Int (text_key (stem name)) (text_key name))
      }
  }
```

### Text and digits in turn

A name is text and runs of digits in turn, beginning with text, which may be
empty. Each octet of text gives one number. A tilde gives -1, so `1~` comes
before `1`. A letter gives its code, and any other octet its code and 256 more,
so letters come before the rest. A zero ends the text.

A run of digits gives the count of its digits without the zeros in front, and
then these digits. So a longer number is larger, and among numbers of one length
the first digit that differs decides. A zero in the place of the next text ends
the name. No key goes on where another one ends, so the key of the whole name
can follow that of the stem.

```ken
fn text_key (text : List UInt8) : List Int =
  match text {
    Nil ↦ Cons Int 0 (Cons Int 0 (Cons Int 0 (Nil Int)));
    Cons first rest ↦
      match is_digit first {
        True ↦ Cons Int 0 (list_append Int (digits_key text) (after_digits rest));
        False ↦ Cons Int (octet_rank first) (text_key rest)
      }
  }

fn after_digits (text : List UInt8) : List Int =
  match text {
    Nil ↦ Cons Int 0 (Nil Int);
    Cons first rest ↦
      match is_digit first {
        True ↦ after_digits rest;
        False ↦ Cons Int (octet_rank first) (text_key rest)
      }
  }

fn octet_rank (octet : UInt8) : Int =
  match octet {
    126 ↦ sub_int 0 1;
    _ ↦
      match is_letter octet {
        True ↦ uint8_to_int octet;
        False ↦ add_int 256 (uint8_to_int octet)
      }
  }

fn digits_key (text : List UInt8) : List Int =
  let digits : List Int =
    digits_from (without_zeros text)
  in
    Cons Int (count_from 0 digits) digits

fn without_zeros (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ Nil UInt8;
    Cons first rest ↦
      match first {
        48 ↦ without_zeros rest;
        _ ↦ text
      }
  }

-- The digits at the start of the text.
fn digits_from (text : List UInt8) : List Int =
  match text {
    Nil ↦ Nil Int;
    Cons first rest ↦
      match is_digit first {
        False ↦ Nil Int;
        True ↦ Cons Int (uint8_to_int first) (digits_from rest)
      }
  }

fn count_from (seen : Int) (digits : List Int) : Int =
  match digits {
    Nil ↦ seen;
    Cons _ rest ↦ count_from (add_int seen 1) rest
  }

fn is_digit (octet : UInt8) : Bool = is_within 48 57 octet

fn is_letter (octet : UInt8) : Bool = bool_or (is_within 65 90 octet) (is_within 97 122 octet)

fn is_within (low : Int) (high : Int) (octet : UInt8) : Bool =
  bool_and (leq_int low (uint8_to_int octet)) (leq_int (uint8_to_int octet) high)
```

### The stem

The stem of a name is what is left without its extensions: `file` is the stem of
`file.tar.gz`. An extension is a dot, a letter or a tilde, and then letters,
digits and tildes. As many as there are at the end of the name go, but the dot
at the start of a name is no part of one.

`ending` reads the name from its end. It keeps the octets that are not in an
extension, and says whether the rest of the name could follow the first letter
of an extension, and whether it begins with such a letter.

```ken
-- What is kept, whether all of it could go on an extension, and whether it begins as
-- one does after the dot.
data Ending = MkEnding (List UInt8) Bool Bool

fn stem (name : List UInt8) : List UInt8 =
  match ending name {
    MkEnding kept _ _ ↦ kept
  }

fn ending (name : List UInt8) : Ending =
  match name {
    Nil ↦ MkEnding (Nil UInt8) True False;
    Cons first rest ↦
      match ending rest {
        MkEnding kept goes_on begins ↦
          match first {
            46 ↦
              match bool_and goes_on begins {
                True ↦ MkEnding (Nil UInt8) True False;
                False ↦ MkEnding (Cons UInt8 first kept) False False
              };
            _ ↦
              let starts : Bool =
                bool_or (is_letter first) (is_tilde first)
              in
                MkEnding
                  (Cons UInt8 first kept)
                  (bool_and goes_on (bool_or starts (is_digit first)))
                  starts
          }
      }
  }

fn is_tilde (octet : UInt8) : Bool =
  match octet {
    126 ↦ True;
    _ ↦ False
  }
```

## Using it

A comparator for a sort is `version_leq`. If many names are compared, keep the
keys.

```ken example
import Algorithm.Sorting.MergeSort (merge_sort)

import Data.Collections.Derived (map)

fn version_order_example_sorted (names : List Bytes) : List Bytes =
  merge_sort Bytes version_leq names

fn version_order_example_with_key (name : Bytes) : Pair (List Int) Bytes =
  mk_pair (List Int) Bytes (version_key name) name

fn version_order_example_leq (x : Pair (List Int) Bytes) (y : Pair (List Int) Bytes) : Bool =
  version_key_leq (pair_fst (List Int) Bytes x) (pair_fst (List Int) Bytes y)

fn version_order_example_read_once (names : List Bytes) : List Bytes =
  map
    (Pair (List Int) Bytes)
    Bytes
    (pair_snd (List Int) Bytes)
    (merge_sort
      (Pair (List Int) Bytes)
      version_order_example_leq
      (map Bytes (Pair (List Int) Bytes) version_order_example_with_key names))
```

Two different names can be equivalent: `a1.9` and `a1.09` are. A tool that needs
one result for every order of its input compares such names by their octets as
well.

## Laws & proofs

The order of the lists is that of the class `Ord`, and the names are compared by
a key. So both laws are those of `Ord`. They are the premises of
`merge_sort_agrees`, and the laws that
[`Comparators`](../../Algorithm/Sorting/Comparators.ken.md) calls `Total` and
`Transitive`.

```ken
pub proof total for version_key_leq
      (x : List Int) (y : List Int)
    : IsTrue (bool_or (version_key_leq x y) (version_key_leq y x)) =
  (Ord_instance_List Int Ord_instance_Int).total x y

pub proof transitive for version_key_leq
      (x : List Int) (y : List Int) (z : List Int)
    : IsTrue (version_key_leq x y)
      → IsTrue (version_key_leq y z)
      → IsTrue (version_key_leq x z) =
  (Ord_instance_List Int Ord_instance_Int).trans x y z

pub proof total for version_leq
      (x : Bytes) (y : Bytes)
    : IsTrue (bool_or (version_leq x y) (version_leq y x)) =
  version_key_leq::total (version_key x) (version_key y)

pub proof transitive for version_leq
      (x : Bytes) (y : Bytes) (z : Bytes)
    : IsTrue (version_leq x y) → IsTrue (version_leq y z) → IsTrue (version_leq x z) =
  version_key_leq::transitive (version_key x) (version_key y) (version_key z)
```

The laws say that this is an order which a sort can use. They do not say which
one: a key that forgot the digits would obey them too. That the order is the one
of GNU coreutils is measured by the test of `examples/sort`, on recorded output.

## Design notes

**A list of numbers, not a comparison in steps.** Text and digits could be
compared directly, part by part, as the rule is usually told. Then the laws
would need a proof of their own for every kind of part. A key puts the whole
rule into one function, and the laws come with the order of lists.

**Digits stay digits.** A run of digits is not turned into one number, so its
length has no bound and a long run costs no more for each digit than a short
one.

**Extensions go first.** Without the stem, `file.tar.gz` and `file1.txt` would
be told apart by `.` and `1`, and the numbered files would stand on both sides
of the others.

## References

- [Version sort ordering](https://www.gnu.org/software/coreutils/manual/html_node/Version-sort-ordering.html):
  the GNU coreutils manual; the rule in words, with examples.
- [Natural sort order](https://en.wikipedia.org/wiki/Natural_sort_order):
  Wikipedia; the idea and its other forms.
- [`Algorithm.Sorting.MergeSort`](../../Algorithm/Sorting/MergeSort.ken.md): a
  sort that takes this order.

## Trust & derivation

The package adds no postulate and no primitive, so its `trusted_base()` delta is
empty. Its laws rest on the instances `Ord Int` and `Ord (List a)` of
[`Core.Classes.LawfulClasses`](../../Core/Classes/LawfulClasses.ken.md) and
inherit the four named axioms of `Ord Int`. The public names are `version_key`,
`version_key_leq`, `version_leq` and the laws. The consumer is `examples/sort`.
