# Prime factorisation of Nat — seed cases

Format: [conformance case format](../../README.md).
Spec: [§32](../../../spec/50-stdlib/68-numerical.md#32-prime-factorisation-of-nat).
Frame: `SPEC-NUMERIC-NAT-FACTOR` at
`71370c8d565c7213121f5ea1414f3f548649dd37`.
AC-1 base: `86eae66e14d73e40ba57fad9b6bc48b9cd35a73e`.

These are authored expectations, not executed cases. The structured
Markdown corpus has no executable runner. The GNU coreutils 9.7 rows
are carried from §32.3; I did not rerun GNU or Ken. Closed evaluation
controls below stay at inputs through 360. The larger GNU inputs are
client observations, not unary-Nat conversion controls.

## Small closed controls

This fixture observes list results only through Nat-valued projections.
It never asserts a closed `Equal (List Nat)` by `Proved`. `nat_at` returns
zero when an index is out of range; each expected nonzero position is
paired with a length check.

```ken
import Algorithm.Numeric.Factor (factors, list_product)
import Core.Classes.LawfulClasses (leq_nat)
import Data.Collections.List (length)
import Data.Numeric.Nat.Order (lt_nat)
import Algorithm.Numeric.Gcd (Divides, MkDivides)

fn nat_at (index : Nat) (values : List Nat) : Nat =
  match index {
    Zero ↦
      match values {
        Nil ↦ Zero;
        Cons head _ ↦ head
      };
    Suc rest_index ↦
      match values {
        Nil ↦ Zero;
        Cons _ rest ↦ nat_at rest_index rest
      }
  }

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two
const five : Nat = 5
const six : Nat = 6
const twelve : Nat = 12
const ninety_seven : Nat = 97
const three_sixty : Nat = 360
const index_one : Nat = Suc Zero
const index_two : Nat = Suc index_one
const index_three : Nat = Suc index_two
const index_four : Nat = Suc index_three
const index_five : Nat = Suc index_four

const out_zero : List Nat = factors Zero
const out_one : List Nat = factors one
const out_two : List Nat = factors two
const out_twelve : List Nat = factors twelve
const out_97 : List Nat = factors ninety_seven
const out_360 : List Nat = factors three_sixty

const out_zero_length : Nat = length Nat out_zero
const out_one_length : Nat = length Nat out_one
const out_two_length : Nat = length Nat out_two
const out_two_first : Nat = nat_at Zero out_two
const out_twelve_length : Nat = length Nat out_twelve
const out_twelve_first : Nat = nat_at Zero out_twelve
const out_twelve_second : Nat = nat_at index_one out_twelve
const out_twelve_third : Nat = nat_at index_two out_twelve
const out_97_length : Nat = length Nat out_97
const out_97_first : Nat = nat_at Zero out_97
const out_360_length : Nat = length Nat out_360
const out_360_first : Nat = nat_at Zero out_360
const out_360_second : Nat = nat_at index_one out_360
const out_360_third : Nat = nat_at index_two out_360
const out_360_fourth : Nat = nat_at index_three out_360
const out_360_fifth : Nat = nat_at index_four out_360
const out_360_sixth : Nat = nat_at index_five out_360

const twin_12_composite : List Nat = Cons Nat two (Cons Nat six (Nil Nat))
const twin_12_unsorted : List Nat =
  Cons Nat three (Cons Nat two (Cons Nat two (Nil Nat)))
const twin_zero_nonempty : List Nat = Cons Nat two (Nil Nat)
const composite_twin_length : Nat = length Nat twin_12_composite
const composite_twin_first : Nat = nat_at Zero twin_12_composite
const composite_twin_second : Nat = nat_at index_one twin_12_composite
const unsorted_twin_length : Nat = length Nat twin_12_unsorted
const unsorted_twin_first : Nat = nat_at Zero twin_12_unsorted
const unsorted_twin_second : Nat = nat_at index_one twin_12_unsorted
const unsorted_twin_third : Nat = nat_at index_two twin_12_unsorted
const zero_twin_length : Nat = length Nat twin_zero_nonempty
const zero_twin_first : Nat = nat_at Zero twin_zero_nonempty
const divides_two_six : Divides two six = MkDivides two six three Refl

-- Closed assertions are Nat/Bool projections, not list equalities.
theorem out_zero_is_empty : Equal Nat out_zero_length Zero = Refl
theorem out_one_is_empty : Equal Nat out_one_length Zero = Refl
theorem out_one_product_is_one : Equal Nat (list_product out_one) one = Refl
theorem out_two_length_is_one : Equal Nat out_two_length one = Refl
theorem out_two_first_is_two : Equal Nat out_two_first two = Refl
theorem out_two_product_is_two : Equal Nat (list_product out_two) two = Refl
theorem out_twelve_length_is_three : Equal Nat out_twelve_length three = Refl
theorem out_twelve_first_is_two : Equal Nat out_twelve_first two = Refl
theorem out_twelve_second_is_two : Equal Nat out_twelve_second two = Refl
theorem out_twelve_third_is_three : Equal Nat out_twelve_third three = Refl
theorem out_twelve_product_is_twelve :
  Equal Nat (list_product out_twelve) twelve = Refl
theorem out_twelve_first_pair_ordered :
  Equal Bool (leq_nat out_twelve_first out_twelve_second) True = Refl
theorem out_twelve_second_pair_ordered :
  Equal Bool (leq_nat out_twelve_second out_twelve_third) True = Refl
theorem out_97_length_is_one : Equal Nat out_97_length one = Refl
theorem out_97_first_is_97 : Equal Nat out_97_first ninety_seven = Refl
theorem out_97_product_is_97 : Equal Nat (list_product out_97) ninety_seven = Refl
theorem out_360_length_is_six : Equal Nat out_360_length six = Refl
theorem out_360_first_is_two : Equal Nat out_360_first two = Refl
theorem out_360_second_is_two : Equal Nat out_360_second two = Refl
theorem out_360_third_is_two : Equal Nat out_360_third two = Refl
theorem out_360_fourth_is_three : Equal Nat out_360_fourth three = Refl
theorem out_360_fifth_is_three : Equal Nat out_360_fifth three = Refl
theorem out_360_sixth_is_five : Equal Nat out_360_sixth five = Refl
theorem out_360_product_is_360 : Equal Nat (list_product out_360) three_sixty = Refl

theorem composite_twin_length_is_two : Equal Nat composite_twin_length two = Refl
theorem composite_twin_first_is_two : Equal Nat composite_twin_first two = Refl
theorem composite_twin_second_is_six : Equal Nat composite_twin_second six = Refl
theorem composite_twin_product_is_twelve :
  Equal Nat (list_product twin_12_composite) twelve = Refl
theorem composite_twin_sorted_pair :
  Equal Bool (leq_nat two six) True = Refl
theorem one_is_less_than_two : Equal Bool (lt_nat one two) True = Refl
theorem two_is_less_than_six : Equal Bool (lt_nat two six) True = Refl

theorem unsorted_twin_length_is_three : Equal Nat unsorted_twin_length three = Refl
theorem unsorted_twin_first_is_three : Equal Nat unsorted_twin_first three = Refl
theorem unsorted_twin_second_is_two : Equal Nat unsorted_twin_second two = Refl
theorem unsorted_twin_third_is_two : Equal Nat unsorted_twin_third two = Refl
theorem unsorted_twin_product_is_twelve :
  Equal Nat (list_product twin_12_unsorted) twelve = Refl
theorem unsorted_twin_first_pair_is_descending :
  Equal Bool (leq_nat three two) False = Refl
theorem unsorted_twin_second_pair_is_ordered :
  Equal Bool (leq_nat two two) True = Refl

theorem zero_twin_length_is_one : Equal Nat zero_twin_length one = Refl
theorem zero_twin_first_is_two : Equal Nat zero_twin_first two = Refl
```

### Small observations

- spec: §32.1–§32.3.
- promise class: durable invariant.
- given: the closed projections above on inputs 0, 1, 2, 12, 97 and 360.
- expect: zero and one have length 0; one has empty product 1. Two has
  length 1, first factor 2 and product 2. Twelve has length 3, factors
  2, 2, 3 and product 12. Ninety-seven has length 1, factor 97 and
  product 97. Three hundred sixty has length 6, factors 2, 2, 2, 3, 3,
  5 and product 360. The output factors are prime and nondecreasing, as
  required by `factor_prime` and `factor_sorted`.
- case scope: finite list lengths, Nat projections and products at those
  six inputs; these are authored closed-evaluation expectations only.
- claimed: these observations match the corresponding §32.3 GNU rows
  and the package's public result contract.
- gap: finite values do not prove any of the four general Completion laws.
- why: lengths and element projections distinguish order, multiplicity,
  and empty output without asking the kernel to close a list equality.

### Refused twin: 12 with a composite factor

- spec: §32.2, `factor_product` and `factor_prime`.
- promise class: durable invariant.
- given: candidate output `[2, 6]` for 12. The closed controls show
  length 2, projections 2 and 6, product `2 * 6 = 12`, and the ordered
  pair `2 <= 6`. The explicit witness `divides_two_six` gives
  `Divides 2 6` with quotient 3.
- expect: refuse the twin by `factor_prime`. For the divisor witness,
  `Prime 6` would require `Or (Equal Nat 2 1) (Equal Nat 2 6)`; neither
  equality holds. Product and sortedness do not distinguish this twin.
  The positive 12 control above has factors 2, 2, 3 and all its members
  satisfy the primality contract.
- closed witness: the alternate list's length, entries, product and
  ordering, plus the concrete divisor witness; no mutation was run.
- claimed: the primality obligation rejects this alternate output while
  preserving the positive 12 result.
- gap: this arithmetic counterexample does not prove `factor_prime` for
  every member of every output list.
- why: the twin preserves two laws and violates only primality.

### Refused twin: 12 in descending order

- spec: §32.2, `factor_product` and `factor_sorted`.
- promise class: durable invariant.
- given: candidate output `[3, 2, 2]` for 12. The closed controls show
  length 3, projections 3, 2, 2, product `3 * (2 * 2) = 12`, and
  `leq_nat 3 2 = False`; the next pair has `leq_nat 2 2 = True`.
- expect: refuse the twin by `factor_sorted`. All three entries are
  prime and the product is 12. The positive control `[2, 2, 3]` has
  both adjacent comparisons true.
- closed witness: the alternate list's length, entries, product and
  adjacent order comparisons; no mutation was run.
- claimed: the sortedness obligation rejects this alternate output
  while preserving the positive 12 result.
- gap: one descending pair does not establish sortedness of every output.
- why: the twin preserves product and primality and violates only order.

### Refused twin: zero with a nonempty output

- spec: §32.2, `factor_zero`.
- promise class: durable invariant.
- given: candidate output `[2]` for zero. Its length and first factor
  are pinned above. The positive controls show `factors Zero` has length
  0 and `factors 2` has length 1 with first factor 2.
- expect: refuse `[2]` by `factor_zero` alone. `factor_product` requires
  a proof that the input is at least one, so it does not apply to zero;
  2 is prime and a singleton list is sorted. The public `factor_zero`
  law requires the empty list.
- closed witness: the alternate's length and first factor, contrasted
  with the zero and two positive controls; no mutation was run.
- claimed: `factor_zero` distinguishes the required empty output from
  the nonempty prime singleton without relying on the other laws.
- gap: this finite observation does not prove the law for arbitrary
  implementations.
- why: the other three Completion laws cannot distinguish this twin at
  zero.

## GNU observations retained from §32.3

These rows reproduce §32.3, not measurements made for this seed. The
large positive inputs remain client-level GNU evidence and are not
converted to unary `Nat` controls.

- `0`: no factors.
- `1`: no factors.
- `2`: `2`.
- `12`: `2 2 3`.
- `97`: `97`.
- `360`: `2 2 2 3 3 5`.
- `1000000007`: `1000000007`.
- `18446744073709551615`: `3 5 17 257 641 65537 6700417`.
- `18446744073709551616`: sixty-four copies of `2`.
- In GNU's C locale, `-5` and `abc` are refused as not valid positive
  integers with exit status 1. These inputs are outside `Nat` and the
  pure package contract.

## Coverage boundary

The seed preserves all §32.3 observations and adds small closed
projections plus the three law-specific twins. It does not establish
any Completion law in general, prove a uniqueness law (deferred by §32),
reproduce GNU measurements, or execute Ken. The large GNU rows do not
assert unary-Nat conversion behavior. The chapter and Factor package are
unchanged by this seed-only change.

Clean-room record: first-party §32, the AC-0 ruling and frame, plus
first-principles arithmetic only. No external source, implementation, or
`local/refs` was consulted; GNU rows are inherited from §32.3, not
measured by this author.
