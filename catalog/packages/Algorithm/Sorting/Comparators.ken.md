# Comparators made from comparators

`Algorithm.Sorting.Comparators` builds the order of a sort from smaller ones:
compare by a key, compare the other way round, and compare by a second order
where the first one finds no difference. Each step keeps what
[`merge_sort_agrees`](MergeSort.ken.md#agreement-with-the-reference-sort) asks
of a comparator: that it is total and transitive.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A tool that sorts often learns its order when it runs. `sort -k2,2n -k1,1r`
compares two lines by a number, then by a word in reverse. A listing of files
compares by size or by time, and then by name. Such an order is put together
from parts, and it differs from run to run, so its laws cannot be proved for one
fixed order. They follow from how it is put together.

Two different elements may be equivalent in these orders: two lines can have the
same key. So the orders are not instances of the class `Ord`, which asks that
equivalent elements are equal.

## Definition

A comparator `le x y` says that `x` may stand before `y`. Two elements are
equivalent if each may stand before the other.

`Total` and `Transitive` name the two laws, so that they can be handed on and
stated in one line. They unfold to the premises of `merge_sort_agrees`.

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_or)

pub fn Total (a : Type) (le : a → a → Bool) : Omega =
  (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x))

pub fn Transitive (a : Type) (le : a → a → Bool) : Omega =
  (x : a) → (y : a) → (z : a) → IsTrue (le x y) → IsTrue (le y z) → IsTrue (le x z)
```

- `by_key` compares two elements by what `key` reads from them.
- `turned` compares the other way round if `reverse` is `True`. Elements that
  are equivalent stay so.
- `then_by` asks `next` about two elements that are equivalent for `first`.
- `all_equivalent` finds no difference. It is where a chain of orders starts or
  ends.

```ken
pub fn by_key (a : Type) (b : Type) (key : a → b) (le : b → b → Bool) (x : a) (y : a) : Bool =
  le (key x) (key y)

pub fn turned (a : Type) (le : a → a → Bool) (reverse : Bool) (x : a) (y : a) : Bool =
  match reverse {
    False ↦ le x y;
    True ↦ le y x
  }

pub fn then_by (a : Type) (first : a → a → Bool) (next : a → a → Bool) (x : a) (y : a) : Bool =
  match first x y {
    False ↦ False;
    True ↦
      match first y x {
        False ↦ True;
        True ↦ next x y
      }
  }

pub fn all_equivalent (a : Type) (x : a) (y : a) : Bool = True
```

## Using it

Here pairs are ordered by their second part, the largest first, and pairs with
the same second part by their first. The proofs have the shape of the order.

```ken example
import Core.Classes.LawfulClasses (leq_nat)

const comparators_example_order : Pair Nat Nat → Pair Nat Nat → Bool =
  then_by
    (Pair Nat Nat)
    (by_key (Pair Nat Nat) Nat (pair_snd Nat Nat) (turned Nat leq_nat True))
    (by_key (Pair Nat Nat) Nat (pair_fst Nat Nat) leq_nat)

theorem comparators_example_total : Total (Pair Nat Nat) comparators_example_order =
  then_by::total
    (Pair Nat Nat)
    (by_key (Pair Nat Nat) Nat (pair_snd Nat Nat) (turned Nat leq_nat True))
    (by_key (Pair Nat Nat) Nat (pair_fst Nat Nat) leq_nat)
    (by_key::total
      (Pair Nat Nat)
      Nat
      (pair_snd Nat Nat)
      (turned Nat leq_nat True)
      (turned::total Nat leq_nat leq_nat::total True))
    (by_key::total (Pair Nat Nat) Nat (pair_fst Nat Nat) leq_nat leq_nat::total)

theorem comparators_example_larger_first
    : Equal Bool
        (comparators_example_order
          (mk_pair Nat Nat (Suc Zero) Zero)
          (mk_pair Nat Nat Zero (Suc Zero)))
        False =
  Proved
```

## Laws & proofs

Comparing by a key and comparing the other way round only use the laws of the
order that they are given, for other elements or for the same ones swapped.

```ken
pub proof total for by_key
      (a : Type) (b : Type) (key : a → b) (le : b → b → Bool) (given : Total b le)
    : Total a (by_key a b key le) =
  λx. λy. given (key x) (key y)

pub proof transitive for by_key
      (a : Type) (b : Type) (key : a → b) (le : b → b → Bool) (given : Transitive b le)
    : Transitive a (by_key a b key le) =
  λx. λy. λz. given (key x) (key y) (key z)

pub proof total for turned
      (a : Type) (le : a → a → Bool) (given : Total a le) (reverse : Bool)
    : Total a (turned a le reverse) =
  match reverse {
    False ↦ given;
    True ↦ λx. λy. given y x
  }

pub proof transitive for turned
      (a : Type) (le : a → a → Bool) (given : Transitive a le) (reverse : Bool)
    : Transitive a (turned a le reverse) =
  match reverse {
    False ↦ given;
    True ↦ λx. λy. λz. λfirst. λsecond. given z y x second first
  }

pub proof total for all_equivalent (a : Type) : Total a (all_equivalent a) = λx. λy. Proved

pub proof transitive for all_equivalent (a : Type) : Transitive a (all_equivalent a) =
  λx. λy. λz. λ_. λ_. Proved
```

For `then_by` the answers of the two orders are enough. `chained` is `then_by`
on those answers: `there` and `back` are what the first order says of the two
elements in either direction, and `next` is what the second one says.

```ken
fn chained (there : Bool) (back : Bool) (next : Bool) : Bool =
  match there {
    False ↦ False;
    True ↦
      match back {
        False ↦ True;
        True ↦ next
      }
  }

theorem chained_total
      (there : Bool) (back : Bool) (next : Bool) (next_back : Bool)
    : IsTrue (bool_or there back)
      → IsTrue (bool_or next next_back)
      → IsTrue (bool_or (chained there back next) (chained back there next_back)) =
  match there {
    False ↦
      match back {
        False ↦ λfirst. λ_. absurd first;
        True ↦ λ_. λ_. Proved
      };
    True ↦
      match back {
        False ↦ λ_. λ_. Proved;
        True ↦ λ_. λsecond. second
      }
  }

pub proof total for then_by
      (a : Type)
      (first : a → a → Bool)
      (next : a → a → Bool)
      (first_law : Total a first)
      (next_law : Total a next)
    : Total a (then_by a first next) =
  λx.
    λy.
      chained_total (first x y) (first y x) (next x y) (next y x) (first_law x y) (next_law x y)
```

Let `x` stand before `y` and `y` before `z`. Then the first order puts `x`
before `z`. If it also puts `z` before `x`, all three are equivalent for it, and
the second order decides each time.

```ken
theorem chained_transitive
      (xy : Bool)
      (yx : Bool)
      (yz : Bool)
      (zy : Bool)
      (xz : Bool)
      (zx : Bool)
      (next_xy : Bool)
      (next_yz : Bool)
      (next_xz : Bool)
    : (IsTrue xy → IsTrue yz → IsTrue xz)
      → (IsTrue zx → IsTrue xy → IsTrue zy)
      → (IsTrue yz → IsTrue zx → IsTrue yx)
      → (IsTrue next_xy → IsTrue next_yz → IsTrue next_xz)
      → IsTrue (chained xy yx next_xy)
      → IsTrue (chained yz zy next_yz)
      → IsTrue (chained xz zx next_xz) =
  match xy {
    False ↦ λ_. λ_. λ_. λ_. λimpossible. λ_. absurd impossible;
    True ↦
      match yz {
        False ↦ λ_. λ_. λ_. λ_. λ_. λimpossible. absurd impossible;
        True ↦
          match xz {
            False ↦ λx_to_z. λ_. λ_. λ_. λ_. λ_. absurd (x_to_z Proved Proved);
            True ↦
              match zx {
                False ↦ λ_. λ_. λ_. λ_. λ_. λ_. Proved;
                True ↦
                  match yx {
                    False ↦ λ_. λ_. λy_to_x. λ_. λ_. λ_. absurd (y_to_x Proved Proved);
                    True ↦
                      match zy {
                        False ↦ λ_. λz_to_y. λ_. λ_. λ_. λ_. absurd (z_to_y Proved Proved);
                        True ↦ λ_. λ_. λ_. λnext_law. next_law
                      }
                  }
              }
          }
      }
  }

pub proof transitive for then_by
      (a : Type)
      (first : a → a → Bool)
      (next : a → a → Bool)
      (first_law : Transitive a first)
      (next_law : Transitive a next)
    : Transitive a (then_by a first next) =
  λx.
    λy.
      λz.
        chained_transitive
          (first x y)
          (first y x)
          (first y z)
          (first z y)
          (first x z)
          (first z x)
          (next x y)
          (next y z)
          (next x z)
          (first_law x y z)
          (first_law z x y)
          (first_law y z x)
          (next_law x y z)
```

## Design notes

**The key is read at each comparison.** `by_key` calls `key` twice for each pair
that the sort compares. If the key costs more than a step or two, put it beside
the element before the sort, and compare by the part that holds it.

**`then_by` asks the second order last.** It is not asked about two elements
that the first order tells apart. A definition through the pair of both answers
would be shorter to prove and would always compare everything.

**Two answers, not three.** An order that answered before, same or after would
ask the first order once and not twice. The sorts and their laws take a
comparator that answers with a `Bool`, and the orders of the classes do too.

## References

- [Lexicographic order](https://en.wikipedia.org/wiki/Lexicographic_order):
  Wikipedia; `then_by` is the lexicographic combination of two orders.
- [Weak ordering](https://en.wikipedia.org/wiki/Weak_ordering#Total_preorders):
  Wikipedia; a total and transitive comparator is a total preorder.
- [Merge sort](MergeSort.ken.md): the sort that asks for these two laws.

## Trust & derivation

The package adds no postulate and no primitive, so its `trusted_base()` delta is
empty. The laws of `then_by` come from a case distinction on the answers, and
the others are the given laws applied. `chained` and its two theorems are
private. The consumers are `Data.Text.VersionOrder` and `examples/sort`.
