# Stable selection of the k greatest-cost candidates

Format: `../../README.md`.
Spec: `spec/50-stdlib/72-optimization.md` §5.
Architect AC-0: `evt_6jzvapng0zdew`.
Assigned base: `7fe6769a8aad434c18e8ef5231b3fa6dd2aad533`.

This seed targets §5 in separate Spec child
`e4124938d279aee94ca3b18da1650ce9eec228e2`. It adds only this conformance
file. The source fences are authored expectations, not executed CV results.
Architect's AC-0 checks are scratch evidence, not official conformance
execution, CI, publication, or landing.

The closed fixture uses distinct labels `A`, `B`, `C`, and `D` with costs
`2`, `1`, `2`, and `3` in input order. It declares no candidate equality,
`DecEq`, or order instance. Stable descending cost order is `[D, A, C, B]`;
the two cost-2 candidates retain their input order.

## Accepted client

The open clients below apply all eight public §5 laws with the parameters
that law quantifies over left open. In particular, the generic clients do
not specialize `cost`, `k`, or `xs` where those are law parameters. The
closed controls assert literal outputs independently of `greatest_k`.

```ken
import Algorithm.Optimization.Argmin
  (argmax,
   cost_ge,
   greatest_k,
   greatest_k_length,
   greatest_k_member,
   greatest_k_sorted,
   greatest_k_ties_earliest,
   greatest_k_costlier_class_selected,
   greatest_k_separation,
   greatest_k_one_nil,
   greatest_k_one_cons)

import Core.Classes.LawfulClasses (IsTrue, leq_nat)

import Data.Collections.Derived
  (eq_from_ord, filter, is_sorted as derived_sorted, length, list_elem, take)

import Data.Collections.NonEmpty (nonempty_cons)

import Data.Numeric.Nat.Order (lt_nat, min)

data Candidate : Type where {
  A : Candidate;
  B : Candidate;
  C : Candidate;
  D : Candidate
}

const one : Nat = Suc Zero

const two : Nat = Suc one

const three : Nat = Suc two

const four : Nat = Suc three

fn seed_cost (x : Candidate) : Nat =
  match x {
    A ↦ two;
    B ↦ one;
    C ↦ two;
    D ↦ three
  }

const input : List Candidate =
  Cons Candidate A (Cons Candidate B (Cons Candidate C (Cons Candidate D (Nil Candidate))))

theorem candidate_a_cost_is_two : Equal Nat (seed_cost A) two = Proved

theorem candidate_b_cost_is_one : Equal Nat (seed_cost B) one = Proved

theorem candidate_c_cost_is_two : Equal Nat (seed_cost C) two = Proved

theorem candidate_d_cost_is_three : Equal Nat (seed_cost D) three = Proved

theorem zero_selects_empty
    : Equal (List Candidate) (greatest_k Candidate seed_cost Zero input) (Nil Candidate) =
  Proved

theorem one_selects_the_highest_cost
    : Equal
        (List Candidate)
        (greatest_k Candidate seed_cost one input)
        (Cons Candidate D (Nil Candidate)) =
  Refl

theorem two_selects_the_highest_and_earliest_tie
    : Equal
        (List Candidate)
        (greatest_k Candidate seed_cost two input)
        (Cons Candidate D (Cons Candidate A (Nil Candidate))) =
  Refl

theorem four_selects_the_full_stable_cost_order
    : Equal
        (List Candidate)
        (greatest_k Candidate seed_cost four input)
        (Cons Candidate D (Cons Candidate A (Cons Candidate C (Cons Candidate B (Nil Candidate))))) =
  Refl

theorem greatest_k_length_open
    (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : Equal Nat
        (length a (greatest_k a cost k xs))
        (min k (length a xs)) =
  greatest_k_length a cost k xs

theorem greatest_k_member_open
    (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a)
    (selected : list_elem a y (greatest_k a cost k xs))
    : list_elem a y xs =
  greatest_k_member a cost k xs y selected

theorem greatest_k_sorted_open
    (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : derived_sorted a (cost_ge a cost) (greatest_k a cost k xs) =
  greatest_k_sorted a cost k xs

theorem greatest_k_ties_earliest_open
    (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (w : a)
    : Equal (List a)
        (filter a (eq_from_ord a (cost_ge a cost) w) (greatest_k a cost k xs))
        (take a
          (length a
            (filter a (eq_from_ord a (cost_ge a cost) w)
              (greatest_k a cost k xs)))
          (filter a (eq_from_ord a (cost_ge a cost) w) xs)) =
  greatest_k_ties_earliest a cost k xs w

theorem greatest_k_costlier_class_selected_open
    (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a) (z : a)
    (selected : list_elem a y (greatest_k a cost k xs))
    (in_input : list_elem a z xs)
    (strictly_costlier : Equal Bool (lt_nat (cost y) (cost z)) True)
    : Equal (List a)
        (filter a (eq_from_ord a (cost_ge a cost) z)
          (greatest_k a cost k xs))
        (filter a (eq_from_ord a (cost_ge a cost) z) xs) =
  greatest_k_costlier_class_selected
    a cost k xs y z selected in_input strictly_costlier

theorem greatest_k_separation_open
    (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a) (z : a)
    (selected : list_elem a y (greatest_k a cost k xs))
    (in_input : list_elem a z xs)
    (absent : list_elem a z (greatest_k a cost k xs) → Bottom)
    : IsTrue (leq_nat (cost z) (cost y)) =
  greatest_k_separation a cost k xs y z selected in_input absent

theorem greatest_k_one_nil_open (a : Type) (cost : a → Nat)
    : Equal (List a)
        (greatest_k a cost (Suc Zero) (Nil a))
        (Nil a) =
  greatest_k_one_nil a cost

theorem greatest_k_one_cons_open
    (a : Type) (cost : a → Nat) (x : a) (rest : List a)
    : Equal (List a)
        (greatest_k a cost (Suc Zero) (Cons a x rest))
        (Cons a (argmax a cost (nonempty_cons a x rest)) (Nil a)) =
  greatest_k_one_cons a cost x rest
```

### `stdlib/optimization/greatest-k-closed-prefixes`

- spec: §5.2.
- promise class: durable invariant.
- given: distinct labels `A`, `B`, `C`, and `D` with costs `2`, `1`, `2`,
  and `3`, in that input order.
- expect: `[]` at `k = 0`; `[D]` at `k = 1`; `[D, A]` at `k = 2`; and
  `[D, A, C, B]` at `k = 4`.
- source assertions: the fixture states each cost and each literal selector
  result; it uses no candidate equality or order instance.
- claimed: these finite results follow stable descending cost selection,
  preserving input order within the tied cost-2 class.
- gap: this fixture does not establish generic selector behavior for every
  candidate type, input, cost function, or count.
- why: the outputs exercise the empty, singleton, tie-cutting, and full-list
  prefixes; `A` must precede `C` at cost 2.

### `stdlib/optimization/greatest-k-length-client`

- spec: §5.1 `greatest_k_length`.
- promise class: durable invariant.
- given: arbitrary `a`, `cost`, `k`, and `xs`.
- expect: the public law proves the output length is
  `min k (length a xs)`.
- source assertion: `greatest_k_length_open` applies the law with all
  quantified parameters open.
- claimed: the generic length law is available to clients.
- gap: this application does not establish the theorem body for all
  inputs; the public law itself carries that contract.
- why: the client does not substitute the finite fixture for the law's
  universally quantified parameters.

### `stdlib/optimization/greatest-k-member-client`

- spec: §5.1 `greatest_k_member`.
- promise class: durable invariant.
- given: arbitrary `a`, `cost`, `k`, `xs`, `y`, and a proof that `y` is
  selected.
- expect: the public law proves `y` is a member of `xs`.
- source assertion: `greatest_k_member_open` passes the open membership
  witness to the law.
- claimed: the generic membership law is available to clients.
- gap: this application does not establish the theorem body for all
  inputs; the public law itself carries that contract.
- why: both the selector parameters and the candidate remain open.

### `stdlib/optimization/greatest-k-sorted-client`

- spec: §5.1 `greatest_k_sorted`.
- promise class: durable invariant.
- given: arbitrary `a`, `cost`, `k`, and `xs`.
- expect: the public law proves the result is sorted by `cost_ge`.
- source assertion: `greatest_k_sorted_open` applies the law with all
  quantified parameters open.
- claimed: the generic sortedness law is available to clients.
- gap: this application does not establish the theorem body for all
  inputs; the public law itself carries that contract.
- why: the client does not specialize the law to the finite fixture.

### `stdlib/optimization/greatest-k-ties-earliest-client`

- spec: §5.1 `greatest_k_ties_earliest`.
- promise class: durable invariant.
- given: arbitrary `a`, `cost`, `k`, `xs`, and cost-class representative
  `w`.
- expect: the selected `w`-class equals the input `w`-class prefix of
  the same length.
- source assertion: `greatest_k_ties_earliest_open` applies the law with
  all quantified parameters open.
- claimed: the generic earliest-tie law is available to clients.
- gap: this application does not establish the theorem body for all
  inputs; the public law itself carries that contract.
- why: the client exercises the law at an arbitrary cost class and bound.

### `stdlib/optimization/greatest-k-costlier-class-selected-client`

- spec: §5.1 `greatest_k_costlier_class_selected`.
- promise class: durable invariant.
- given: arbitrary `a`, `cost`, `k`, `xs`, `y`, and `z`, with `y`
  selected, `z` in the input, and `cost y < cost z`.
- expect: the public law equates the full `z` cost class in the result
  and input.
- source assertion: `greatest_k_costlier_class_selected_open` passes the
  open membership witnesses and strict-cost premise to the law.
- claimed: the generic costlier-class law is available to clients.
- gap: this application does not establish the theorem body for all
  inputs; the public law itself carries that contract.
- why: the selector parameters and both candidates remain open.

### `stdlib/optimization/greatest-k-separation-client`

- spec: §5.1 `greatest_k_separation`.
- promise class: durable invariant.
- given: arbitrary `a`, `cost`, `k`, `xs`, `y`, and `z`, with `y`
  selected, `z` in the input, and `z` absent from the result.
- expect: the public law proves `cost z ≤ cost y`.
- source assertion: `greatest_k_separation_open` passes the open
  membership and absence evidence to the law.
- claimed: the generic separation law is available to clients.
- gap: this application does not establish the theorem body for all
  inputs; the public law itself carries that contract.
- why: the selector parameters and candidates remain open.

### `stdlib/optimization/greatest-k-one-nil-client`

- spec: §5.1 `greatest_k_one_nil`.
- promise class: durable invariant.
- given: arbitrary `a` and `cost`, with `k = 1` and an empty input.
- expect: the public law proves the result is `Nil`.
- source assertion: `greatest_k_one_nil_open` applies the law with the
  cost function left open.
- claimed: the generic empty-input law is available to clients.
- gap: this application does not establish the theorem body for all
  cost functions; the public law itself carries that contract.
- why: `k` and `xs` are fixed by this law; `a` and `cost` remain open.

### `stdlib/optimization/greatest-k-one-cons-client`

- spec: §5.1 `greatest_k_one_cons`.
- promise class: durable invariant.
- given: arbitrary `a`, `cost`, `x`, and `rest`, with `k = 1` and input
  `Cons x rest`.
- expect: the public law equates the result to the singleton containing
  `argmax` on that nonempty input.
- source assertion: `greatest_k_one_cons_open` applies the law with
  `a`, `cost`, `x`, and `rest` left open.
- claimed: the generic one-element law is available to clients.
- gap: this application does not establish the theorem body for all
  nonempty inputs; the public law itself carries that contract.
- why: `k` and the list constructor are fixed by this law; all its other
  parameters remain open.

## Refuse selecting a later tied candidate

For this refusal, use a fresh copy of the complete accepted client above
and append only the twin below. It changes the result asserted by the
accepted `k = 2` control from `[D, A]` to `[D, C]`, preserving the equality
form and proof form.

### `stdlib/optimization/reject-greatest-k-late-tie`

- spec: §5.1 ties-earliest and §5.2 finite controls.
- promise class: durable invariant.
- given: the accepted `k = 2` control on the same labels, costs, and
  input order.
- expect: the claim `[D, C]` is refused as the `k = 2` result.
- source assertion: the twin uses the same selector expression and
  `Equal (List Candidate)` claim form as the accepted `k = 2` control.
- claimed: the later cost-2 candidate `C` cannot displace the earlier
  cost-2 candidate `A` at the tie boundary.
- gap: this one input does not characterize every violation of the
  earliest-tie law.
- why: the claimed result omits `A`, contrary to §5's earliest-tie rule
  and the accepted same-input control. The refusal is grounded in that
  contract, not in any particular prover diagnostic or failure of `Refl`.

```ken
theorem greatest_k_late_tie_twin
    : Equal
        (List Candidate)
        (greatest_k Candidate seed_cost two input)
        (Cons Candidate D (Cons Candidate C (Nil Candidate))) =
  Refl
```

## Evidence boundary and provenance

The public law applications and finite controls are authored expectations,
not executed by CV. Architect AC-0 records scratch checks on a different
worktree and binary; those checks are not official conformance execution.
The scratch refusal of `[D, C]` at `Refl` is an observation, not a
promised diagnostic. This seed asserts refusal because the result violates
the §5 earliest-tie contract. It does not assert a specific error kind,
message, span, or proof-form diagnostic.

Provenance: first-party Ken materials only—the Spec child
`e4124938d279aee94ca3b18da1650ce9eec228e2`, Architect AC-0
`evt_6jzvapng0zdew`, Steward base designation `evt_571ws6vgn41wm`,
and the existing `seed-least-k.md` pattern. No external references,
`local/refs`, or copyleft material were consulted.