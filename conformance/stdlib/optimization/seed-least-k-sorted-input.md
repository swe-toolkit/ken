# Least-k is the prefix of cost-sorted input

Format: `../../README.md`.
Spec: `spec/50-stdlib/72-optimization.md` §4.11, as ruled by
Architect AC-0 `evt_67wayeqjm357k`.
Base: `478e560b53061318df159ea1b1095c81407e7a1f`.

The §4.11 contract is the parallel Spec child; it is not present in this
seed's exact base. These cases use the name, type, proof route and seed
fixtures settled by AC-0.

## Open public application

### `stdlib/optimization/least-k-sorted-input-open`

- promise class: normative compatibility vector.
- spec: §4.11.
- given: an arbitrary `a`, `cost`, `k` and `xs`, with a proof that `xs`
  is sorted by `cost_le a cost`.
- expect: the open client checks and applies `least_k_sorted_input` to
  its still-open `xs`, `k` and sortedness premise.
- measured: the checked client applies the public law while `xs` and
  `k` remain open.
- claimed: for any cost-sorted input, `least_k` equals the first `k`
  elements of that input, with no additional length bound.
- gap: applying the public theorem does not independently check its proof
  body or its trust identity set; those are separate review and package-test
  gates.
- why: with `xs` and `k` open, computation cannot establish the result;
  the row exercises the public law application.

```ken
import Algorithm.Optimization.Argmin (least_k, cost_le, least_k_sorted_input)
import Data.Collections.Derived (take, is_sorted)

theorem open_least_k_sorted_input
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
      (sorted_xs : is_sorted a (cost_le a cost) xs)
    : Equal (List a) (least_k a cost k xs) (take a k xs) =
  least_k_sorted_input a cost k xs sorted_xs
```

## Closed controls

### `stdlib/optimization/least-k-sorted-input-closed-controls`

- promise class: durable invariant.
- spec: §4.11.
- given: the accepted closed block below, with `unsorted = [P, Q]`
  at costs `2, 1` and `k = 1`, plus `tied = [R, Q, P]` at costs
  `1, 1, 2` and `k = 2`.
- expect: the unsorted controls establish `least_k = [Q]` and
  `take = [P]`. The tied input is sorted, and `least_k`, `take` and the
  law application all yield `[R, Q]`.
- measured: the unsorted output controls and the tied output controls are
  separate `Refl` declarations; `c_law_tied` applies the public law.
- claimed: the premise distinguishes sorted inputs from an unsorted input;
  a cost tie in sorted input order remains in that order.
- gap: these closed controls are fixed witnesses, not a proof of the
  generic law.
- why: the cost-2 first candidate differs from the cost-1 selection, while
  the sorted tie checks that selection preserves the input order.

```ken
import Algorithm.Optimization.Argmin (least_k, cost_le, least_k_sorted_input)
import Data.Collections.Derived (take, is_sorted, sort)
import Core.Classes.LawfulClasses (leq_nat)

data Candidate : Type where {
  P : Candidate;
  Q : Candidate;
  R : Candidate
}

const one : Nat = Suc Zero
const two : Nat = Suc one

fn seed_cost (x : Candidate) : Nat =
  match x {
    P ↦ two;
    Q ↦ one;
    R ↦ one
  }

const unsorted : List Candidate = Cons Candidate P (Cons Candidate Q (Nil Candidate))

const tied : List Candidate =
  Cons Candidate R (Cons Candidate Q (Cons Candidate P (Nil Candidate)))

theorem v_least_one_unsorted
    : Equal (List Candidate) (least_k Candidate seed_cost one unsorted) (Cons Candidate Q (Nil Candidate)) =
  Refl

theorem v_take_one_unsorted
    : Equal (List Candidate) (take Candidate one unsorted) (Cons Candidate P (Nil Candidate)) =
  Refl

theorem v_least_two_tied
    : Equal (List Candidate) (least_k Candidate seed_cost two tied)
        (Cons Candidate R (Cons Candidate Q (Nil Candidate))) =
  Refl

theorem v_take_two_tied
    : Equal (List Candidate) (take Candidate two tied)
        (Cons Candidate R (Cons Candidate Q (Nil Candidate))) =
  Refl

theorem tied_is_sorted : is_sorted Candidate (cost_le Candidate seed_cost) tied =
  (proof sorted for sort)
    Candidate
    (cost_le Candidate seed_cost)
    (λx. λy. (proof total for leq_nat) (seed_cost x) (seed_cost y))
    tied

theorem c_law_tied
    : Equal (List Candidate) (least_k Candidate seed_cost two tied) (take Candidate two tied) =
  least_k_sorted_input Candidate seed_cost two tied tied_is_sorted
```

The tie `R, Q` has equal cost and stays in input order. `Q, R` would also
be sorted, so a result of `[Q, R]` would expose a reordering.

## Refuse the unsorted prefix without the premise

### `stdlib/optimization/reject-least-k-sorted-input-as-prefix`

- promise class: durable invariant.
- spec: §4.11.
- given: make a fresh complete copy of the accepted closed block above
  and append only this claim:

```ken
theorem twin_unsorted_prefix
    : Equal (List Candidate) (least_k Candidate seed_cost one unsorted) (take Candidate one unsorted) =
  Refl
```

- expect: the accepted prefix checks; the appended false equality refuses
  at its own `Refl`. Do not pin a diagnostic.
- measured: the prefix controls show `least_k` yields `[Q]` and `take`
  yields `[P]` for the same input, cost function and bound.
- claimed: the prefix equality is not valid without the sortedness
  premise.
- gap: this is one unsorted counterexample, not a characterization of
  every unsorted input.
- why: the only change from the accepted law application is omitting its
  premise; the fixed outputs are distinct.

## Refuse a false sortedness premise

### `stdlib/optimization/reject-least-k-sorted-input-with-false-premise`

- promise class: durable invariant.
- spec: §4.11.
- given: make another fresh complete copy of the accepted closed block
  and append only this law-shaped claim with `Proved` as its premise:

```ken
theorem twin_law_unsorted
    : Equal (List Candidate) (least_k Candidate seed_cost one unsorted) (take Candidate one unsorted) =
  least_k_sorted_input Candidate seed_cost one unsorted Proved
```

- expect: the accepted prefix checks; the appended claim refuses because
  `Proved` does not prove that `unsorted` is cost-sorted. Do not pin a
  diagnostic.
- measured: the same closed controls distinguish the two result lists;
  `tied_is_sorted` supplies a positive sortedness control.
- claimed: the public law does not license the equality on an input that
  fails its premise.
- gap: the refusal is witnessed on this one false premise; it does not
  specify a diagnostic or classify all false premises.
- why: costs `2` then `1` at `k = 1` leave `unsorted` outside the law's
  sorted-input domain.

There is no open converse twin: a mismatched arrow can refuse even when the
claim is true. The closed twins carry the false claims.

## Evidence boundary

Architect AC-0 D0 `evt_67wayeqjm357k` on the exact base rules the theorem
name, type, proof route and these fixtures. The reviewed parallel Spec child
is `759388d7b5ddae1f96bd2ad4e554d122974af292` (`evt_jshz76k2qgmm`). These
are authored expectations, not official seed execution. The package test owns
the provider trust identity-set check. No CI, publication, landing or measured
landed-trust result is claimed.
