# Minimum selection under a reversed cost

Format: `../../README.md`.
Spec child: `0964f4ecadfba4107481451e0382bf26fc258812`;
`spec/50-stdlib/72-optimization.md` §3.10.
Steward frame: `evt_3ggsj3am2zg5v`.
Architect AC-0: `evt_4s7twack1z03n`.

This seed is authored but unexecuted. No claim is made that the official
conformance runner has executed it.

The public law equates selected candidates when `reversed` and `cost`
satisfy the pointwise strict-order reversal for every pair. It does not
require a transform on Nat. The fixture uses labels `[0, 1, 2]`, costs
`[1, 2, 2]`, and reversed costs `[1, 0, 0]`. Both selectors choose the
earlier tied optimum, label `1`. On `[0, 1]`, the same cost `[1, 2]`
selects distinct minimum and maximum labels, `0` and `1`.

The open client applies the public law and separately proves its premise
for all Nat labels. Closed Nat results use `Proved`, as measured by
Architect AC-0; do not substitute `Refl`. AC-0 also observed that the
open law goal does not close with `Refl` or bare `Proved`. Those are
scratch observations only, not seed requirements or normative claims
about open proof forms.

## Accepted client

The complete block accepts. Its tie controls compute both selectors
independently before applying the law. The pointwise premise proof covers
all pairs, not only the labels in the selected list.

```ken
import Algorithm.Optimization.Argmin (argmin, argmax, argmin_reversed_cost_argmax)
import Data.Collections.NonEmpty (NonEmpty, nonempty_cons)
import Data.Numeric.Nat.Order (lt_nat)

const one : Nat = Suc Zero
const two : Nat = Suc one

fn label_cost (n : Nat) : Nat =
  match n {
    Zero ↦ one;
    Suc m ↦ two
  }

fn reversed_cost (n : Nat) : Nat =
  match n {
    Zero ↦ one;
    Suc m ↦ Zero
  }

const labelled : NonEmpty Nat =
  nonempty_cons Nat Zero (Cons Nat one (Cons Nat two (Nil Nat)))

const pair : NonEmpty Nat =
  nonempty_cons Nat Zero (Cons Nat one (Nil Nat))

theorem reversed_open
      (a : Type) (cost : a → Nat) (reversed : a → Nat)
      (reverses : (x : a) → (y : a) → Equal Bool (lt_nat (reversed x) (reversed y)) (lt_nat (cost y) (cost x)))
      (xs : NonEmpty a)
    : Equal a (argmin a reversed xs) (argmax a cost xs) =
  argmin_reversed_cost_argmax a cost reversed reverses xs

theorem reverses_labels (x : Nat) (y : Nat)
    : Equal Bool (lt_nat (reversed_cost x) (reversed_cost y)) (lt_nat (label_cost y) (label_cost x)) =
  match x {
    Zero ↦ match y { Zero ↦ Proved; Suc m ↦ Proved };
    Suc n ↦ match y { Zero ↦ Proved; Suc m ↦ Proved }
  }

theorem argmax_tie_earliest : Equal Nat (argmax Nat label_cost labelled) one = Proved

theorem argmin_tie_earliest : Equal Nat (argmin Nat reversed_cost labelled) one = Proved

theorem tie_instance
    : Equal Nat (argmin Nat reversed_cost labelled) (argmax Nat label_cost labelled) =
  argmin_reversed_cost_argmax Nat label_cost reversed_cost reverses_labels labelled

theorem pair_argmin : Equal Nat (argmin Nat label_cost pair) Zero = Proved

theorem pair_argmax : Equal Nat (argmax Nat label_cost pair) one = Proved
```

### stdlib/optimization/argmin-reversed-cost

- spec: §3.10; the premise reverses the strict cost comparison pointwise.
- promise class: durable invariant.
- given: `[0, 1, 2]`, `label_cost`, `reversed_cost`, and the full
  pointwise proof `reverses_labels`.
- expect: the program accepts; both tie controls and `tie_instance` select
  label `1`; the pair controls select `0` for argmin and `1` for argmax.
- measured: the open law application, all-pairs premise proof, both
  independent tied results, and both distinct pair results.
- claimed: under the pointwise premise, the generic law equates selections;
  the fixture also retains the earliest label on a tie.
- gap: these finite-carrier results do not establish the generic theorem
  for every carrier, cost, reversed cost, or nonempty input.
- controls: `argmax_tie_earliest` and `argmin_tie_earliest` independently
  pin the tie result; `pair_argmin` and `pair_argmax` show the selectors
  differ when the costs are strictly ordered.
- why: the costs tie at labels `1` and `2`; label `1` is the earlier
  of the tied optima under both cost functions.

## Refuse equality without a reversed cost

On a fresh copy of the complete accepted client above, append only the
following declaration. It uses the same cost for both selectors, so the
pair's minimum and maximum are different. It does not apply the public
law or try to satisfy its premise.

```ken
theorem unreversed_twin
    : Equal Nat (argmin Nat label_cost pair) (argmax Nat label_cost pair) =
  Proved
```

### stdlib/optimization/reject-argmin-argmax-unreversed-cost

- spec: §3.10; its cross-selector law requires the reversed comparison.
- promise class: durable invariant.
- given: a fresh accepted prefix followed by `unreversed_twin`.
- expect: the prefix accepts; `unreversed_twin` refuses with
  `KernelRejected(TypeMismatch)` in its own declaration. Do not pin a
  numeric span or GlobalIds.
- measured: the prefix establishes the two selected values on `pair`; the
  appended `Proved` claim asserts that those distinct values are equal.
- claimed: the same cost on both sides does not make the minimum and
  maximum selections equal for this pair.
- gap: this one pair does not characterize every invalid cross-selector
  equality or every failure of the premise.
- controls: `pair_argmin` and `pair_argmax` both accept with `Proved`,
  establishing the two different values before the twin.
- why: the twin is a direct false value claim, not a refusal caused by
  supplying a false premise to the law.

## Evidence boundary

The expectations are grounded in §3.10, first-party Ken, the Steward
frame, and Architect AC-0. No external references, `local/refs`, or
copyleft references were consulted. AC-0's package and scratch results
are not execution of this Markdown seed. No local tests, official
conformance-runner execution, CI, publication, landing, or landed-trust
measurement is claimed.
