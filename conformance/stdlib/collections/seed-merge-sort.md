# Stable merge sort — seed cases

Format: [conformance case format](../../README.md).
Spec: [collections §3.8][spec].

[spec]: ../../../spec/50-stdlib/57-collections-and-views.md#38-stable-merge-sort

These are authored expectations for `Algorithm.Sorting.MergeSort`. The public
package and its checked Completion laws are owed by the catalog child; the
Architect's scratch D0 is not that package or a conformance run.

## Shared prefix for the closed cases

The items pair a key with a payload. Only the key participates in comparison;
`A1` and `D1` stand for distinct payloads at key 1. Reuse the prefix from a
clean checker state for each refused case, appending only that case's block.

```ken
import Algorithm.Sorting.MergeSort (merge, merge_sort)

import Core.Classes.LawfulClasses (leq_nat)

import Data.Collections.Derived (sort)

data Payload : Type where {
  PayloadA : Payload;
  PayloadB : Payload;
  PayloadC : Payload;
  PayloadD : Payload
}

data Item : Type where {
  MkItem : Nat → Payload → Item
}

fn item_key (item : Item) : Nat =
  match item {
    MkItem key payload ↦ key
  }

fn by_key (x : Item) (y : Item) : Bool = leq_nat (item_key x) (item_key y)

const one : Nat = Suc Zero

const two : Nat = Suc one

const three : Nat = Suc two

const nat_input : List Nat =
  Cons Nat three (Cons Nat one (Cons Nat two (Cons Nat one (Nil Nat))))

const nat_sorted : List Nat =
  Cons Nat one (Cons Nat one (Cons Nat two (Cons Nat three (Nil Nat))))

const a1 : Item = MkItem one PayloadA

const b3 : Item = MkItem three PayloadB

const c2 : Item = MkItem two PayloadC

const d1 : Item = MkItem one PayloadD

const item_input : List Item =
  Cons Item b3 (Cons Item a1 (Cons Item c2 (Cons Item d1 (Nil Item))))

const item_sorted : List Item =
  Cons Item a1 (Cons Item d1 (Cons Item c2 (Cons Item b3 (Nil Item))))

const only_a : List Item = Cons Item a1 (Nil Item)

const only_d : List Item = Cons Item d1 (Nil Item)

const a_then_d : List Item = Cons Item a1 only_d

theorem ascending_with_duplicate
    : Equal (List Nat) (merge_sort Nat leq_nat nat_input) nat_sorted =
  Refl

theorem stable_payload_order
    : Equal (List Item) (merge_sort Item by_key item_input) item_sorted =
  Refl

theorem reference_has_same_payload_order
    : Equal (List Item) (sort Item by_key item_input) item_sorted =
  Refl

theorem left_tie_first : Equal (List Item) (merge Item by_key only_a only_d) a_then_d = Refl
```

## stdlib/collections/merge-sort-stable

- spec: §3.8, the `merge_sort` and `merge` operations.
- given: the four checks in the shared prefix.
- expect: accepts, with `Refl` in all four checks.
- why: `[3,1,2,1]` becomes `[1,1,2,3]`, with both ones retained. The tied
  payloads in `[B3,A1,C2,D1]` fall in different halves; sorting yields
  `[A1,D1,C2,B3]`, matching insertion sort. The singleton merge isolates
  left-on-tie behavior.

## stdlib/collections/merge-sort-refuses-swapped-tie

- spec: §3.8, stable order within an equal-key class.
- given: the same input and multiplicities as `stable_payload_order`, but
  the result swaps only `A1` and `D1`.
- expect: rejects with elaborator `TypeMismatch` (`E0038`),
  ``Refl expects an `Eq`-shaped goal`` at the final `Refl` in `swapped_tie`.
- why: checking keys or counts alone would miss the reordered payloads.

Append to the shared prefix alone:

```ken
const item_swapped : List Item =
  Cons Item d1 (Cons Item a1 (Cons Item c2 (Cons Item b3 (Nil Item))))

theorem swapped_tie : Equal (List Item) (merge_sort Item by_key item_input) item_swapped = Refl
```

## stdlib/collections/merge-sort-refuses-dropped-duplicate

- spec: §3.8, equality to the reference sort as lists.
- given: the same input as `stable_payload_order`, but the sorted result
  drops only `D1`.
- expect: rejects with elaborator `TypeMismatch` (`E0038`),
  ``Refl expects an `Eq`-shaped goal`` at the final `Refl` in
  `dropped_duplicate`.
- why: the remaining keys are still ascending; sortedness alone would miss
  the lost occurrence.

Append to the shared prefix alone:

```ken
const item_dropped : List Item = Cons Item a1 (Cons Item c2 (Cons Item b3 (Nil Item)))

theorem dropped_duplicate : Equal (List Item) (merge_sort Item by_key item_input) item_dropped =
  Refl
```

The negative checks compare the same `Refl` form to its accepted control.
Do not substitute `Proved`, which has a different refusal layer and does not
close the true nonempty list equalities either.

## stdlib/collections/merge-sort-agreement-law

- spec: §3.8, `merge_sort_agrees`.
- given: an abstract comparator with totality and transitivity and an open
  input list.
- expect: accepts by applying the public theorem at the stated type.
- why: a client can transfer the reference sort's laws without requiring
  decidable equality of payloads or a stronger order. This open call checks
  the contract, not the body of the generic proof.

Check this block independently of the shared prefix:

```ken
import Algorithm.Sorting.MergeSort (merge_sort, merge_sort_agrees)

import Core.Classes.LawfulClasses (IsTrue, bool_or)

import Data.Collections.Derived (sort)

theorem open_sort_agrees
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (xs : List a)
    : Equal (List a) (merge_sort a le xs) (sort a le xs) =
  merge_sort_agrees a le total transitive xs
```

## stdlib/collections/merge-completion-law-clients

- spec: §3.8, `merge_sorted` and `merge_perm`.
- given: open left and right lists. The sortedness client provides totality
  and sortedness of each input; the count client provides only a counting
  comparator in addition to the data inputs to `merge`.
- expect: both public theorem applications accept when the catalog child
  supplies the checked proofs. These two rows are not covered by D0.
- why: the clients exercise the different premises and exact binder orders;
  neither accepts from a closed computation of an example merge.

Check this block independently of the shared prefix:

```ken
import Algorithm.Sorting.MergeSort (merge, merge_sorted, merge_perm)

import Core.Classes.LawfulClasses (IsTrue, bool_or)

import Data.Collections.Derived (is_sorted, list_append, Perm)

theorem open_merge_sorted
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (xs : List a)
      (ys : List a)
      (sx : is_sorted a le xs)
      (sy : is_sorted a le ys)
    : is_sorted a le (merge a le xs ys) =
  merge_sorted a le total xs ys sx sy

theorem open_merge_perm
      (a : Type) (le : a → a → Bool) (xs : List a) (ys : List a) (eqf : a → a → Bool)
    : Perm a eqf (list_append a xs ys) (merge a le xs ys) =
  merge_perm a le xs ys eqf
```

## stdlib/collections/merge-and-sort-boundaries

- spec: §3.8, empty-side merge, head selection, and sort base cases.
- given: `[3,1]` with either side empty, then with right input `[2]`;
  sorted runs `[1,3]` and `[2]`; empty and singleton sort inputs.
- expect: the empty-side results are both `[3,1]`. The unordered merge
  returns `[2,3,1]`; the sorted-run merge returns `[1,2,3]`. Sorting `[]`
  and `[2]` returns `[]` and `[2]`, respectively.
- why: each empty arm preserves its other input even when unsorted. With
  both inputs populated, the merge takes the smaller right head and does
  not repair a descending remainder. The ordered run interleaves rather
  than appending. The sort rows check outputs, not fuel branch reachability.

Append this block to a fresh copy of the shared prefix. `Proved` is used
only for the true empty-list equality, whose goal reduces to `Top`.
The nonempty equalities still use `Refl`.

```ken
const only_two : List Nat = Cons Nat two (Nil Nat)

const unordered_run : List Nat = Cons Nat three (Cons Nat one (Nil Nat))

const ordered_run : List Nat = Cons Nat one (Cons Nat three (Nil Nat))

const unordered_result : List Nat = Cons Nat two unordered_run

const interleaved : List Nat = Cons Nat one (Cons Nat two (Cons Nat three (Nil Nat)))

theorem merge_empty_left
    : Equal (List Nat) (merge Nat leq_nat (Nil Nat) unordered_run) unordered_run =
  Refl

theorem merge_empty_right
    : Equal (List Nat) (merge Nat leq_nat unordered_run (Nil Nat)) unordered_run =
  Refl

theorem merge_does_not_repair
    : Equal (List Nat) (merge Nat leq_nat unordered_run only_two) unordered_result =
  Refl

theorem merge_interleaves
    : Equal (List Nat) (merge Nat leq_nat ordered_run only_two) interleaved =
  Refl

theorem merge_sort_empty : Equal (List Nat) (merge_sort Nat leq_nat (Nil Nat)) (Nil Nat) =
  Proved

theorem merge_sort_singleton : Equal (List Nat) (merge_sort Nat leq_nat only_two) only_two =
  Refl
```
