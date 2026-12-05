# Greatest-k invariance under a strict-order-preserving cost transform

Format: `../../README.md`.
Spec: `spec/50-stdlib/72-optimization.md` §§5.2, 5.3.
Frame: `SPEC-OPTIMIZATION-GREATEST-K-COST-ORDER-INVARIANT` from the supplied
`tmp/exit-frames` directory.
Spec child: `78ee0042daa94e77903815950ebbe6870870bcdc`.
Assembled parent: `15b3ef350f56d70e53e53db30e8c370fd35cda7d`.
Assigned base: `9bae6ec6a679ac0141eb71c67cb04693360bd929`.

Scope: AC-2's open public-law application and one refused counterexample to
an unconditional extension. The finite fixture does not characterize every
transform that fails `same_order`.

The source blocks are authored expectations, not CV run results. No test,
official conformance execution, CI, publication, or landing is claimed.

For input `[A, B, C, D]` with costs `[2, 1, 2, 3]`, stable descending
selection at `k = 2` returns `[D, A]`. A constant-zero `flatten` ties all
costs and preserves the input prefix `[A, B]`. It violates `same_order` at
`i = 1`, `j = 2`: the original comparison is `True`, while the flattened
comparison is `False`.

## Accepted public-law client

The application keeps `cost`, `f`, `k`, and `xs` open. `same_order` is the
only premise, in the exact form of §5.3.

```ken
import Algorithm.Optimization.Argmin
  (greatest_k, greatest_k_cost_order_invariant)

import Core.Function.Combinators (comp)

import Data.Numeric.Nat.Order (lt_nat)

theorem greatest_k_cost_order_invariant_open
    (a : Type) (cost : a → Nat) (f : Nat → Nat)
    (same_order : (i : Nat) → (j : Nat) →
      Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
    (k : Nat) (xs : List a)
  : Equal (List a)
      (greatest_k a (comp a Nat Nat f cost) k xs)
      (greatest_k a cost k xs) =
    greatest_k_cost_order_invariant a cost f same_order k xs
```

### `stdlib/optimization/greatest-k-cost-order-invariance-open`

- spec: §5.3 public law.
- promise class: durable invariant.
- given: arbitrary `a`, `cost`, `f`, `k`, and `xs`, with a `same_order`
  proof for every pair of natural costs.
- expect: accept the public-law application and establish equality of the
  transformed and original selected lists.
- source assertion: the theorem applies `greatest_k_cost_order_invariant`
  with `cost`, `f`, `k`, and `xs` left open.
- claimed: clients can use the checked law with only its stated premise.
- gap: one application checks availability and the public type, not the
  theorem body for every candidate type, cost, transform, bound, or list.
- why: no law-quantified value is specialized to the finite fixture.

## Refuse an unconditional flattening claim

Use a fresh copy of the accepted client and append only the false claim below.
The twin includes the open law application and accepted finite controls before
that claim, so its refusal is not a parse, import, or fixture failure.

```ken
import Algorithm.Optimization.Argmin
  (greatest_k, greatest_k_cost_order_invariant)

import Core.Function.Combinators (comp)

import Data.Numeric.Nat.Order (lt_nat)

data Candidate : Type where {
  A : Candidate;
  B : Candidate;
  C : Candidate;
  D : Candidate
}

const one : Nat = Suc Zero

const two : Nat = Suc one

const three : Nat = Suc two

fn seed_cost (x : Candidate) : Nat =
  match x {
    A ↦ two;
    B ↦ one;
    C ↦ two;
    D ↦ three
  }

fn flatten (c : Nat) : Nat = Zero

const seed_input : List Candidate =
  Cons Candidate A (Cons Candidate B (Cons Candidate C
    (Cons Candidate D (Nil Candidate))))

theorem greatest_k_cost_order_invariant_open
    (a : Type) (cost : a → Nat) (f : Nat → Nat)
    (same_order : (i : Nat) → (j : Nat) →
      Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
    (k : Nat) (xs : List a)
  : Equal (List a)
      (greatest_k a (comp a Nat Nat f cost) k xs)
      (greatest_k a cost k xs) =
    greatest_k_cost_order_invariant a cost f same_order k xs

theorem original_shortlist
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost two seed_input)
        (Cons Candidate D (Cons Candidate A (Nil Candidate))) =
  Refl

theorem flattened_shortlist
    : Equal (List Candidate)
        (greatest_k Candidate
          (comp Candidate Nat Nat flatten seed_cost) two seed_input)
        (Cons Candidate A (Cons Candidate B (Nil Candidate))) =
  Refl

theorem original_comparison
    : Equal Bool (lt_nat one two) True = Proved

theorem flattened_comparison
    : Equal Bool (lt_nat (flatten one) (flatten two)) False = Proved

theorem flattened_keeps_original
    : Equal (List Candidate)
        (greatest_k Candidate
          (comp Candidate Nat Nat flatten seed_cost) two seed_input)
        (Cons Candidate D (Cons Candidate A (Nil Candidate))) =
  Refl
```

### `stdlib/optimization/reject-unconditional-greatest-k-cost-order-invariant`

- spec: §5.2 finite controls and §5.3 premise boundary.
- promise class: durable invariant.
- given: the accepted prefix above, with labels `[A, B, C, D]`, costs
  `[2, 1, 2, 3]`, `k = 2`, and `flatten c = Zero`.
- expect: accept the prefix and its `[D, A]` / `[A, B]` controls; reject the
  final claim that the flattened selection is `[D, A]`. Do not pin a
  diagnostic.
- source assertion: the false claim uses the same selector and equality
  shape as the accepted controls, but supplies no `same_order` premise.
- claimed: the premise cannot be dropped from the list-invariance law.
- gap: this one constant transform is a counterexample, not a
  characterization of every transform that violates `same_order`.
- why: flattening makes `lt_nat (flatten one) (flatten two)` false while
  `lt_nat one two` is true; stable selection therefore returns `[A, B]`,
  not `[D, A]`.

## Evidence boundary and provenance

The accepted and refused source blocks are expectations, not execution
results. Architect AC-0 (`evt_2ksnq85przc02`) is scratch evidence, not an
official conformance run, CI, publication, or landing. No diagnostic or
proof-form failure is promised.

Provenance is first-party: Spec child
`78ee0042daa94e77903815950ebbe6870870bcdc`, Architect AC-0
`evt_2ksnq85przc02`, Steward route `evt_1adhxk5ygn714`, and the supplied
`tmp/exit-frames` frame `SPEC-OPTIMIZATION-GREATEST-K-COST-ORDER-INVARIANT`.
The least-k cost-order seed is the format pattern. No external references,
`local/refs`, or copyleft material were consulted.
