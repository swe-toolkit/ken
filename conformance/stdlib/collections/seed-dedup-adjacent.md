# Adjacent-duplicate removal — seed cases

Format: [conformance case format](../../README.md).
Spec: [collections §3.9][spec].

[spec]: ../../../spec/50-stdlib/57-collections-and-views.md#39-adjacent-duplicate-removal

These cases target `Algorithm.Sorting.Dedup`. The catalog child owes the
package and its checked Completion laws; scratch checks are not a run
against that completed package.

## stdlib/collections/dedup-adjacent-runs

- spec: §3.9, `dedup`.
- given: `[1,1,2,1]` and sorted `[1,1,2,3,3]`, using `eq_from_ord Nat
  leq_nat`; also the sorted keys with payloads `[A1,B1,C2,D3,E3]`, comparing
  only the keys.
- expect: accepts. The outputs are `[1,2,1]`, `[1,2,3]` and `[A1,C2,D3]`,
  respectively.
- why: separated equal values survive; equal adjacent keys collapse; the
  whole first item of each run survives, not an arbitrary item of its key.

Use this block as the shared prefix for the two refused cases. Append
only one refused block at a time in a fresh checker invocation.

```ken
import Algorithm.Sorting.Dedup (dedup)

import Core.Classes.LawfulClasses (leq_nat)

import Data.Collections.Derived (eq_from_ord)

def Item = Pair Nat Nat

const one : Nat = Suc Zero

const two : Nat = Suc one

const three : Nat = Suc two

fn nat_eq (x : Nat) (y : Nat) : Bool = eq_from_ord Nat leq_nat x y

fn same_key (x : Item) (y : Item) : Bool = nat_eq (pair_fst Nat Nat x) (pair_fst Nat Nat y)

const separated_input : List Nat =
  Cons Nat one (Cons Nat one (Cons Nat two (Cons Nat one (Nil Nat))))

const separated_output : List Nat = Cons Nat one (Cons Nat two (Cons Nat one (Nil Nat)))

const sorted_input : List Nat =
  Cons Nat one (Cons Nat one (Cons Nat two (Cons Nat three (Cons Nat three (Nil Nat)))))

const sorted_output : List Nat = Cons Nat one (Cons Nat two (Cons Nat three (Nil Nat)))

const a1 : Item = mk_pair Nat Nat one Zero

const b1 : Item = mk_pair Nat Nat one one

const c2 : Item = mk_pair Nat Nat two two

const d3 : Item = mk_pair Nat Nat three three

const e3 : Item = mk_pair Nat Nat three (Suc three)

const item_input : List Item =
  Cons Item a1 (Cons Item b1 (Cons Item c2 (Cons Item d3 (Cons Item e3 (Nil Item)))))

const item_output : List Item = Cons Item a1 (Cons Item c2 (Cons Item d3 (Nil Item)))

theorem separated_equal_value_survives
    : Equal (List Nat) (dedup Nat nat_eq separated_input) separated_output =
  Refl

theorem sorted_runs_collapse : Equal (List Nat) (dedup Nat nat_eq sorted_input) sorted_output =
  Refl

theorem first_payload_survives
    : Equal (List Item) (dedup Item same_key item_input) item_output =
  Refl
```

## stdlib/collections/dedup-refuses-global-removal

- spec: §3.9, no removal across distinct runs.
- given: the input of `separated_equal_value_survives`, with only the
  expected output changed to `[1,2]`.
- expect: rejects at the final `Refl` of `global_removal` with elaborator
  `TypeMismatch` (`E0038`), ``Refl expects an `Eq`-shaped goal``.
- why: the false twin loses the final `1` despite its separate run.

```ken
const global_output : List Nat = Cons Nat one (Cons Nat two (Nil Nat))

theorem global_removal : Equal (List Nat) (dedup Nat nat_eq separated_input) global_output =
  Refl
```

## stdlib/collections/dedup-refuses-last-payload

- spec: §3.9, first payload wins.
- given: the input of `first_payload_survives`, with only the expected
  output changed to `[B1,C2,E3]`.
- expect: rejects at the final `Refl` of `last_payload` with elaborator
  `TypeMismatch` (`E0038`), ``Refl expects an `Eq`-shaped goal``.
- why: the keys and their order are unchanged, but the false twin keeps
  the last payload of each repeated-key run instead of the first.

```ken
const last_output : List Item = Cons Item b1 (Cons Item c2 (Cons Item e3 (Nil Item)))

theorem last_payload : Equal (List Item) (dedup Item same_key item_input) last_output = Refl
```

## stdlib/collections/dedup-completion-law-clients

- spec: §3.9, Completion laws.
- given: an independent client importing the four public laws and applying
  each to open arguments at its stated result type.
- expect: accepts when the catalog child supplies the checked package.
- why: the closed rows do not guard the law names, premises or result
  types. These applications do not substitute for checking the law bodies.

```ken
import Algorithm.Sorting.Dedup
  (dedup, dedup_sublist, dedup_no_adjacent, dedup_covers, dedup_sorted_distinct)

import Core.Logic.Conjunction (And)

import Data.Collections.Derived (map, filter, list_elem, list_append, is_sorted, eq_from_ord)

theorem use_dedup_sublist
      (a : Type) (eq : a → a → Bool) (xs : List a)
    : ‖ (marked : List (Pair Bool a)) × (source : Equal
          (List a)
          (map (Pair Bool a) a (pair_snd Bool a) marked)
          xs) × Equal
        (List a)
        (map (Pair Bool a) a (pair_snd Bool a) (filter (Pair Bool a) (pair_fst Bool a) marked))
        (dedup a eq xs) ‖ =
  dedup_sublist a eq xs

theorem use_dedup_no_adjacent
      (a : Type)
      (eq : a → a → Bool)
      (xs : List a)
      (before : List a)
      (x : a)
      (y : a)
      (after : List a)
      (split : Equal
        (List a)
        (dedup a eq xs)
        (list_append a before (Cons a x (Cons a y after))))
    : Equal Bool (eq x y) False =
  dedup_no_adjacent a eq xs before x y after split

theorem use_dedup_covers
      (a : Type)
      (eq : a → a → Bool)
      (reflexive : (x : a) → Equal Bool (eq x x) True)
      (symmetric : (x : a) → (y : a) → Equal Bool (eq x y) True → Equal Bool (eq y x) True)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (eq x y)
        True
        → Equal
        Bool
        (eq y z)
        True
        → Equal
        Bool
        (eq x z)
        True)
      (xs : List a)
      (x : a)
      (member : list_elem a x xs)
    : ‖ (y : a) × And (list_elem a y (dedup a eq xs)) (Equal Bool (eq x y) True) ‖ =
  dedup_covers a eq reflexive symmetric transitive xs x member

theorem use_dedup_sorted_distinct
      (a : Type)
      (le : a → a → Bool)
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
      (sorted : is_sorted a le xs)
      (before : List a)
      (x : a)
      (between : List a)
      (y : a)
      (after : List a)
      (split : Equal
        (List a)
        (dedup a (eq_from_ord a le) xs)
        (list_append a before (Cons a x (list_append a between (Cons a y after)))))
    : Equal Bool (eq_from_ord a le x y) False =
  dedup_sorted_distinct a le transitive xs sorted before x between y after split
```

## stdlib/collections/dedup-compares-with-last-kept

- spec: §3.9, comparison against the last kept element for arbitrary
  Bool comparators.
- given: `[A,B,C]` with a symmetric comparator that relates `A` to both
  `B` and `C`, but does not relate `B` to `C`. It is not transitive:
  `B` relates to `A` and `A` to `C`, but `B` does not relate to `C`.
- expect: accepts, with output `[A]`.
- why: discarding `B` leaves `A` as the comparison point, so `C` is also
  discarded. A previous-input scan would compare `B` to `C` and keep `C`.

Check this block independently of the shared prefix:

```ken
import Algorithm.Sorting.Dedup (dedup)

data Token : Type where {
  A : Token;
  B : Token;
  C : Token
}

fn near (x : Token) (y : Token) : Bool =
  match x {
    A ↦ True;
    B ↦
      match y {
        A ↦ True;
        B ↦ True;
        C ↦ False
      };
    C ↦
      match y {
        A ↦ True;
        B ↦ False;
        C ↦ True
      }
  }

const input : List Token = Cons Token A (Cons Token B (Cons Token C (Nil Token)))

const expected : List Token = Cons Token A (Nil Token)

theorem compares_with_last_kept : Equal (List Token) (dedup Token near input) expected = Refl
```
