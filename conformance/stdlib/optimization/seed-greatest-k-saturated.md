# A greatest-cost shortlist covering the input is the full sort

Format: `../../README.md`.
Spec: `spec/50-stdlib/72-optimization.md` §5.5, Spec child
`5f77ffb7d27abf2a81c5492c6aa44ab99fca9513`.
Base: `2bd4c10a28b62fa97cbe43aee3bcea896b4e8755`.
Architect AC-0: `evt_575bzz8gtspwq`.

Status: authored expectations, not executed by CV. The seed checks the open
public-law application, closed list values at bounds four and nine, the short
result at bound three, and isolated refusals of two false result claims. It
does not verify the generic proof body. CV ran no builds, tests, `ken check`,
or seed fences. No official conformance, CI, publication, or landing is
claimed.

The closed fixture uses distinct labels `A`, `B`, `C`, and `D` with costs
`2`, `1`, `2`, and `3` in input order. It declares no candidate equality,
`DecEq`, or order instance. Stable descending cost order is `[D, A, C, B]`;
the tied `A` and `C` retain their input order.

## Open public application

The public client leaves `a`, `cost`, `k`, and `xs` open and preserves the
length-bound premise.

```ken
import Algorithm.Optimization.Argmin
  (greatest_k, cost_ge, greatest_k_saturated)
import Core.Classes.LawfulClasses (leq_nat)
import Data.Collections.Derived (sort)
import Data.Collections.List (length)

theorem greatest_k_saturated_open
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : Equal Bool (leq_nat (length a xs) k) True
      → Equal (List a)
          (greatest_k a cost k xs)
          (sort a (cost_ge a cost) xs) =
  greatest_k_saturated a cost k xs
```

### `stdlib/optimization/greatest-k-saturated-open`

- spec: §5.5, `greatest_k_saturated`.
- promise class: durable invariant.
- given: arbitrary `a`, `cost`, `k`, and `xs`, with the bound premise.
- expect: accept the open public-law application.
- measured: Architect AC-0 applied the law with its arguments open in
  scratch; it did not execute this seed fence.
- claimed: a client can use the law with its stated premise and conclusion.
- gap: applying the public proof does not verify its generic proof body.
- why: all law parameters remain open and the bound stays explicit.

## Closed accepted fixture

The same input and cost function are used at `k = 4`, `k = 9`, and
`k = 3`. The first two bounds cover the input; the short bound returns
only the first three entries. The law applications use `Proved` for the
Bool premise, not for a closed list equality.

```ken
import Algorithm.Optimization.Argmin
  (greatest_k, cost_ge, greatest_k_saturated)
import Core.Classes.LawfulClasses (leq_nat)
import Data.Collections.Derived (sort)
import Data.Collections.List (length)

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
const nine : Nat = Suc (Suc (Suc (Suc (Suc four))))

fn seed_cost (x : Candidate) : Nat =
  match x {
    A ↦ two;
    B ↦ one;
    C ↦ two;
    D ↦ three
  }

const input : List Candidate =
  Cons Candidate A
    (Cons Candidate B
      (Cons Candidate C
        (Cons Candidate D (Nil Candidate))))

const full_sorted : List Candidate =
  Cons Candidate D
    (Cons Candidate A
      (Cons Candidate C
        (Cons Candidate B (Nil Candidate))))

const top_three : List Candidate =
  Cons Candidate D (Cons Candidate A (Cons Candidate C (Nil Candidate)))

theorem v_sort
    : Equal (List Candidate)
        (sort Candidate (cost_ge Candidate seed_cost) input)
        full_sorted =
  Refl

theorem v_greatest_four
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost four input)
        full_sorted =
  Refl

theorem v_greatest_nine
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost nine input)
        full_sorted =
  Refl

theorem v_greatest_three
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost three input)
        top_three =
  Refl

theorem c_law_four
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost four input)
        (sort Candidate (cost_ge Candidate seed_cost) input) =
  greatest_k_saturated Candidate seed_cost four input Proved

theorem c_law_nine
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost nine input)
        (sort Candidate (cost_ge Candidate seed_cost) input) =
  greatest_k_saturated Candidate seed_cost nine input Proved
```

### `stdlib/optimization/greatest-k-saturated-closed-results`

- spec: §5.5, with input `[A, B, C, D]` and costs `[2, 1, 2, 3]`.
- promise class: durable invariant.
- given: the closed fixture, with bounds four, nine, and three.
- expect: `sort` and `greatest_k` at four and nine yield
  `[D, A, C, B]`; `greatest_k` at three yields `[D, A, C]`; both
  saturated-law applications accept.
- measured: Architect AC-0 reports these Refl value controls and the law
  applications with true Bool premises accepted in scratch. It did not
  execute this seed fence.
- claimed: bounds covering the input return the full stable descending
  sort, while the shorter bound returns only its first three entries.
- gap: these closed rows do not establish the generic law.
- why: the `k = 3` control is shorter than the full sort, while four and
  nine cover the four-element input.

## Refuse the input-order result

Append only `r_input_order` to a fresh complete copy of the accepted
closed client above. The accepted prefix must check before the false
claim is considered.

```ken
import Algorithm.Optimization.Argmin
  (greatest_k, cost_ge, greatest_k_saturated)
import Core.Classes.LawfulClasses (leq_nat)
import Data.Collections.Derived (sort)
import Data.Collections.List (length)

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
const nine : Nat = Suc (Suc (Suc (Suc (Suc four))))

fn seed_cost (x : Candidate) : Nat =
  match x {
    A ↦ two;
    B ↦ one;
    C ↦ two;
    D ↦ three
  }

const input : List Candidate =
  Cons Candidate A
    (Cons Candidate B
      (Cons Candidate C
        (Cons Candidate D (Nil Candidate))))

const full_sorted : List Candidate =
  Cons Candidate D
    (Cons Candidate A
      (Cons Candidate C
        (Cons Candidate B (Nil Candidate))))

const top_three : List Candidate =
  Cons Candidate D (Cons Candidate A (Cons Candidate C (Nil Candidate)))

theorem v_sort
    : Equal (List Candidate)
        (sort Candidate (cost_ge Candidate seed_cost) input)
        full_sorted =
  Refl

theorem v_greatest_four
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost four input)
        full_sorted =
  Refl

theorem v_greatest_nine
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost nine input)
        full_sorted =
  Refl

theorem v_greatest_three
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost three input)
        top_three =
  Refl

theorem c_law_four
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost four input)
        (sort Candidate (cost_ge Candidate seed_cost) input) =
  greatest_k_saturated Candidate seed_cost four input Proved

theorem c_law_nine
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost nine input)
        (sort Candidate (cost_ge Candidate seed_cost) input) =
  greatest_k_saturated Candidate seed_cost nine input Proved

theorem r_input_order
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost four input)
        input =
  Refl
```

### `stdlib/optimization/refuse-greatest-k-saturated-as-input-order`

- spec: §5.5, the false claim that the `k = 4` result is the input
  order.
- promise class: durable invariant.
- given: a fresh complete accepted prefix followed only by `r_input_order`.
- expect: the prefix accepts and the false result claim refuses within
  its own declaration. No diagnostic class, wrapper, message, exact span,
  or `GlobalId` is required.
- measured: Architect AC-0 reports the input-order claim refused by
  `Refl` in scratch; it did not execute this seed fence.
- claimed: a bound covering the input returns the stable cost sort, not
  the input order.
- gap: this fixture does not characterize every candidate list or cost.
- controls: `v_greatest_four` accepts the full sorted result at the same
  bound and with the same `Refl` terminal.
- why: `[D, A, C, B]` differs from `[A, B, C, D]` at the first entry.

## Refuse reversed order within the tie

Append only `r_reversed_ascending` to another fresh complete copy of the
accepted closed client. The only difference from the preceding refusal
case is the final false claim.

```ken
import Algorithm.Optimization.Argmin
  (greatest_k, cost_ge, greatest_k_saturated)
import Core.Classes.LawfulClasses (leq_nat)
import Data.Collections.Derived (sort)
import Data.Collections.List (length)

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
const nine : Nat = Suc (Suc (Suc (Suc (Suc four))))

fn seed_cost (x : Candidate) : Nat =
  match x {
    A ↦ two;
    B ↦ one;
    C ↦ two;
    D ↦ three
  }

const input : List Candidate =
  Cons Candidate A
    (Cons Candidate B
      (Cons Candidate C
        (Cons Candidate D (Nil Candidate))))

const full_sorted : List Candidate =
  Cons Candidate D
    (Cons Candidate A
      (Cons Candidate C
        (Cons Candidate B (Nil Candidate))))

const top_three : List Candidate =
  Cons Candidate D (Cons Candidate A (Cons Candidate C (Nil Candidate)))

const reversed_ascending : List Candidate =
  Cons Candidate D
    (Cons Candidate C
      (Cons Candidate A
        (Cons Candidate B (Nil Candidate))))

theorem v_sort
    : Equal (List Candidate)
        (sort Candidate (cost_ge Candidate seed_cost) input)
        full_sorted =
  Refl

theorem v_greatest_four
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost four input)
        full_sorted =
  Refl

theorem v_greatest_nine
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost nine input)
        full_sorted =
  Refl

theorem v_greatest_three
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost three input)
        top_three =
  Refl

theorem c_law_four
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost four input)
        (sort Candidate (cost_ge Candidate seed_cost) input) =
  greatest_k_saturated Candidate seed_cost four input Proved

theorem c_law_nine
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost nine input)
        (sort Candidate (cost_ge Candidate seed_cost) input) =
  greatest_k_saturated Candidate seed_cost nine input Proved

theorem r_reversed_ascending
    : Equal (List Candidate)
        (greatest_k Candidate seed_cost four input)
        reversed_ascending =
  Refl
```

### `stdlib/optimization/refuse-greatest-k-saturated-reversed-ascending`

- spec: §5.5, the false `k = 4` result `[D, C, A, B]`.
- promise class: durable invariant.
- given: another fresh complete accepted prefix followed only by
  `r_reversed_ascending`.
- expect: the prefix accepts and the false result claim refuses within
  its own declaration. No diagnostic class, wrapper, message, exact span,
  or `GlobalId` is required.
- measured: Architect AC-0 reports the reversed-ascending claim refused
  by `Refl` in scratch; it did not execute this seed fence.
- claimed: the full result retains the input order of tied candidates.
- gap: this fixture does not characterize every tied candidate list.
- controls: `v_greatest_four` accepts `[D, A, C, B]` at the same bound
  and with the same `Refl` terminal.
- why: `[D, C, A, B]` reverses only the tied `A` and `C` relative to
  the accepted result.

## Independent expected-result derivation

Candidate `D` has the greatest cost, `3`; `B` has the least cost, `1`;
`A` and `C` tie at `2`. Stable descending cost order places `D` first,
keeps `A` before `C` as in the input, and places `B` last:
`[D, A, C, B]`. At `k = 4` and `k = 9`, the bound covers all four
entries, so both results are the full list. At `k = 3`, only its first
three entries remain: `[D, A, C]`. Input order `[A, B, C, D]` is not
the full descending sort, and `[D, C, A, B]` reverses the tied pair.

## Evidence boundary and provenance

Architect AC-0 `evt_575bzz8gtspwq` reports the open application, closed
results, true Bool premises, and false result refusals from scratch on
`707ed4103`. These are not execution of these seed fences or official
conformance-runner results. The new export is specified by the Spec parent
but absent from the Argmin catalog at the seed base
`2bd4c10a28b62fa97cbe43aee3bcea896b4e8755`; its import is an authored
expectation. CV ran no builds, tests, `ken check`, or seed fences. No CI,
publication, or landing is claimed.

Provenance: first-party Ken materials only—the Steward frame
`SPEC-OPTIMIZATION-GREATEST-K-SATURATED`, Spec child
`5f77ffb7d27abf2a81c5492c6aa44ab99fca9513`, Architect AC-0
`evt_575bzz8gtspwq`, existing optimization seeds, the conformance format,
and the independent derivation above. No external references,
`local/refs`, or copyleft material were consulted.
