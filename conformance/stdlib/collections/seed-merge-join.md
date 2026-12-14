# Joining two sorted inputs on a key — seed cases

Format: [conformance case format](../../README.md).
Spec: [collections §3.11][join]; contrast [§3.10][compare].

[join]:
  ../../../spec/50-stdlib/57-collections-and-views.md#311-joining-two-sorted-inputs-on-a-key
[compare]:
  ../../../spec/50-stdlib/57-collections-and-views.md#310-comparing-two-sorted-inputs

These cases target `Algorithm.Sorting.MergeJoin`. The closed equalities
check one fixture, not the general Completion laws.

## stdlib/collections/merge-join-cross-product

- spec: §3.11, `merge_join` and the multiplicity in `merge_join_count`.
- given: first-input keys `a b b c`, second-input keys `b b d`. Records
  have a key and a payload; the comparator uses only the key. Name the
  first run `b1, b2` and the second run `b1', b2'` to distinguish records
  whose keys compare as equal.
- expect: accepts. The full output, in order, is `FirstOnly a`,
  `InBoth b1 b1'`, `InBoth b1 b2'`, `InBoth b2 b1'`, `InBoth b2 b2'`,
  `FirstOnly c`, `SecondOnly d`. The count of joined `b` rows is `2 × 2 = 4`.
- why: equal-key runs give the cross product, in first-input order and
  then in second-input order within each first record's partners.
  Counting alone cannot detect a reordered product or a wrong payload.

Check this block by itself first. It also confirms that the §3.10 walk
on the same inputs yields two joined `b` rows.

```ken
import Algorithm.Sorting.MergeJoin (merge_join)

import Algorithm.Sorting.SortedCompare
  (Compared, FirstOnly, SecondOnly, InBoth, compared_common, sorted_compare)

import Core.Classes.LawfulClasses (leq_nat)

import Data.Collections.Derived (count, eq_from_ord)

import Data.Numeric.Nat.Arithmetic (mul)

def Item = Pair Nat Nat

def Row = Compared Item

const key_a : Nat = Zero

const key_b : Nat = Suc key_a

const key_c : Nat = Suc key_b

const key_d : Nat = Suc key_c

const two : Nat = Suc (Suc Zero)

const four : Nat = Suc (Suc two)

fn key_le (x : Item) (y : Item) : Bool = leq_nat (pair_fst Nat Nat x) (pair_fst Nat Nat y)

const a_line : Item = mk_pair Nat Nat key_a Zero

const left_b1 : Item = mk_pair Nat Nat key_b Zero

const left_b2 : Item = mk_pair Nat Nat key_b (Suc Zero)

const c_line : Item = mk_pair Nat Nat key_c Zero

const right_b1 : Item = mk_pair Nat Nat key_b two

const right_b2 : Item = mk_pair Nat Nat key_b (Suc two)

const d_line : Item = mk_pair Nat Nat key_d Zero

const first_input : List Item =
  Cons Item a_line (Cons Item left_b1 (Cons Item left_b2 (Cons Item c_line (Nil Item))))

const second_input : List Item =
  Cons Item right_b1 (Cons Item right_b2 (Cons Item d_line (Nil Item)))

const expected_rows : List Row =
  Cons
    Row
    (FirstOnly Item a_line)
    (Cons
      Row
      (InBoth Item left_b1 right_b1)
      (Cons
        Row
        (InBoth Item left_b1 right_b2)
        (Cons
          Row
          (InBoth Item left_b2 right_b1)
          (Cons
            Row
            (InBoth Item left_b2 right_b2)
            (Cons Row (FirstOnly Item c_line) (Cons Row (SecondOnly Item d_line) (Nil Row)))))))

fn count_b (items : List Item) : Nat = count Item (eq_from_ord Item key_le) left_b1 items

fn joined_b (rows : List Row) : Nat = count_b (compared_common Item rows)

const join_rows : List Row = merge_join Item key_le first_input second_input

const one_for_one_rows : List Row = sorted_compare Item key_le first_input second_input

const input_product : Nat = mul (count_b first_input) (count_b second_input)

theorem rows_in_order : Equal (List Row) join_rows expected_rows = Refl

theorem product_is_four : Equal Nat input_product four = Proved

theorem join_has_input_product : Equal Nat (joined_b join_rows) input_product = Proved

theorem one_for_one_has_two : Equal Nat (joined_b one_for_one_rows) two = Proved
```

## stdlib/collections/merge-join-refuses-one-for-one

- spec: §3.11, multiplicity, versus §3.10's one-for-one pairing.
- given: the same inputs and count as above, replacing only `merge_join`
  with `sorted_compare` in the result under test. That walk pairs
  `b1` with `b1'` and `b2` with `b2'`, not all four combinations.
- expect: rejects the equality of the twin's joined `b` count (two)
  with the unchanged input product (four). Append this block to the
  shared block and check in a fresh invocation. The last theorem is
  refused because its `Proved` body cannot witness that equality, not
  because of an import, parse, or termination failure.
- why: consuming both heads on every match omits the two cross-pairs.

```ken
theorem one_for_one_has_input_product : Equal Nat (joined_b one_for_one_rows) input_product =
  Proved
```
