# Least-k shortlist composition and stable ties

Format: `../../README.md`.
Spec: `spec/50-stdlib/72-optimization.md` §4.10.
Architect AC-0: `evt_4v7m17epkxbn6`.
Authoring base: `944ac7e2064e58203e96b95d1ec9ccde6c2ec41a`, tree
`8a074da58ca2702054c79fdb9be772aa0cd065b6`.

Architect AC-0 checked the public law and the client probes in scratch on
that base. Those scratch observations are not execution of this authored
seed. Cases below pin the open public-law clients and closed values;
refusing an attempted proof method alone is not evidence that the
proposition is false.

## Open public clients

### `stdlib/optimization/sort-sorted-fixed-open`

- promise class: durable invariant.
- spec: §4.10, attached `sort::sorted_fixed`.
- given: arbitrary `a`, `le`, and `xs`, with
  `sorted_xs : is_sorted a le xs`; import `is_sorted` and `sort` from
  Derived.
- expect: the open client accepts by direct application of the public
  attached law, with no computation or extra premise.
- measured (source assertion): the body applies the attached proof to
  arbitrary `a`, `le`, `xs`, and `sorted_xs`.
- claimed: a list known sorted by `le` is fixed by `sort`, without a
  totality or transitivity premise on `le`.
- gap: this client checks the public law's usability and type, not its
  proof body or trust delta.
- why: all inputs stay open; removing or privatizing the attached law
  makes this direct use unavailable, even if Argmin has a private copy.

```ken
import Data.Collections.Derived (is_sorted, sort)

theorem sorted_fixed_generic
      (a : Type) (le : a → a → Bool) (xs : List a)
      (sorted_xs : is_sorted a le xs)
    : Equal (List a) (sort a le xs) xs =
  (proof sorted_fixed for sort) a le xs sorted_xs
```

### `stdlib/optimization/least-k-shortlist-open`

- promise class: durable invariant.
- spec: §4.10, `least_k_shortlist`.
- given: arbitrary carrier, cost function, bounds, and list; apply the
  public theorem with all arguments open.
- expect: the generic client accepts with selective imports.
- measured: the client type-checks by applying the public law, without
  reducing the list or bounds.
- claimed: callers can use shortlist composition for arbitrary inputs,
  with no premise on the input or bounds.
- gap: this client does not independently check the theorem's proof body.
- why: the variables remain open, so computation on a closed fixture
  cannot establish this application.

```ken
import Algorithm.Optimization.Argmin (least_k, least_k_shortlist)
import Data.Numeric.Nat.Arithmetic (add)

theorem least_k_shortlist_generic
      (a : Type) (cost : a → Nat) (k : Nat) (m : Nat) (xs : List a)
    : Equal (List a) (least_k a cost k (least_k a cost (add k m) xs))
        (least_k a cost k xs) =
  least_k_shortlist a cost k m xs
```

## Open proof-method controls

These use the same open goal as the accepted client. They test two
insufficient proof methods, not falsity of the public law.

### `stdlib/optimization/least-k-shortlist-open-refl-refuses`

- promise class: durable invariant.
- spec: §4.10, `least_k_shortlist`.
- given: the open generic goal above, with `Refl` as its proof.
- expect: refusal at `Refl` with `ElabError::TypeMismatch`, reason
  `Refl: the two sides of the goal are not convertible`.
- measured: AC-0 observed this refusal at the terminal `Refl` on the
  same open signature.
- claimed: the open theorem is not established by definitional
  convertibility alone.
- gap: this refusal does not establish falsity; the accepted public-law
  client and closed controls are separate evidence.
- why: arbitrary input and bounds leave the outer re-sort in the goal.

```ken
import Algorithm.Optimization.Argmin (least_k)
import Data.Numeric.Nat.Arithmetic (add)

theorem x_open_refl
      (a : Type) (cost : a → Nat) (k : Nat) (m : Nat) (xs : List a)
    : Equal (List a) (least_k a cost k (least_k a cost (add k m) xs))
        (least_k a cost k xs) =
  Refl
```

### `stdlib/optimization/least-k-shortlist-prefix-alone-refuses`

- promise class: durable invariant.
- spec: §4.10 and §4.5, `least_k_shortlist` and
  `least_k_prefix`.
- given: the same open generic goal, using only the existing prefix law
  as the proof.
- expect: refusal with `K0004 KernelRejected(TypeMismatch)`; the
  remaining re-sort prevents the prefix law from closing this goal.
- measured: AC-0 observed the rejection on the open signature with the
  prefix-law application below.
- claimed: `least_k_prefix` alone does not establish shortlist
  composition.
- gap: this is one attempted proof term, not a claim about every
  possible derivation. It is not used as a falsity witness.
- why: the prefix law relates `least_k` to `take`, while the nested
  `least_k` still sorts its input.

```ken
import Algorithm.Optimization.Argmin (least_k, least_k_prefix)
import Data.Collections.Derived (take)
import Data.Numeric.Nat.Arithmetic (add)

theorem x_prefix_only
      (a : Type) (cost : a → Nat) (k : Nat) (m : Nat) (xs : List a)
    : Equal (List a) (least_k a cost k (least_k a cost (add k m) xs))
        (least_k a cost k xs) =
  sym
    (List a)
    (least_k a cost k xs)
    (take a k (least_k a cost (add k m) xs))
    (least_k_prefix a cost k m xs)
```

## Closed identity-cost controls

### `stdlib/optimization/least-k-shortlist-closed`

- promise class: durable invariant.
- spec: §4.10.
- given: input `[1, 2]`, identity cost, and `k = m = 1`.
- expect: the whole block accepts, including the value controls, the
  closed equality, and its public-law application.
- measured: AC-0 observed `least_k 1 input = [1]`,
  `least_k 2 input = [1, 2]`, and widening after the one-item result
  still gives `[1]`.
- claimed: this fixture satisfies shortlist composition, while fixing
  the endpoints used by the swapped-nesting counterexample below.
- gap: a closed fixture does not establish the generic theorem.
- why: applying `least_k 2` to the already shortened `[1]` cannot
  recover the removed second item.

```ken
import Algorithm.Optimization.Argmin (least_k, least_k_shortlist)
import Data.Numeric.Nat.Arithmetic (add)

const one : Nat = Suc Zero
const two : Nat = Suc one

fn identity_cost (x : Nat) : Nat = x

const input : List Nat = Cons Nat one (Cons Nat two (Nil Nat))

theorem v_least_one
    : Equal (List Nat) (least_k Nat identity_cost one input)
        (Cons Nat one (Nil Nat)) =
  Refl

theorem v_least_two
    : Equal (List Nat) (least_k Nat identity_cost (add one one) input)
        (Cons Nat one (Cons Nat two (Nil Nat))) =
  Refl

theorem v_widen_short
    : Equal
        (List Nat)
        (least_k Nat identity_cost (add one one)
          (least_k Nat identity_cost one input))
        (Cons Nat one (Nil Nat)) =
  Refl

theorem c_closed_shortlist
    : Equal
        (List Nat)
        (least_k Nat identity_cost one
          (least_k Nat identity_cost (add one one) input))
        (least_k Nat identity_cost one input) =
  Refl

theorem c_law_shortlist
    : Equal
        (List Nat)
        (least_k Nat identity_cost one
          (least_k Nat identity_cost (add one one) input))
        (least_k Nat identity_cost one input) =
  least_k_shortlist Nat identity_cost one one input
```

## Swapped-nesting counterexample

### `stdlib/optimization/least-k-shortlist-swapped-nesting-refuses`

- promise class: durable invariant.
- spec: §4.10.
- given: the fresh accepted prefix below, with input `[1, 2]` and
  identity cost; append the false swapped-nesting equality.
- expect: the prefix accepts, and `x_swapped_nesting` refuses at its
  own `Refl` with `E0038` (`ElabError::TypeMismatch`), reason text
  “Refl expects an `Eq`-shaped goal”.
- measured: the accepted controls independently produce `[1]` for
  widening after the one-item result and `[1, 2]` for direct selection.
  AC-0 observed the twin's refusal at its final `Refl`.
- claimed: selecting `k + m` from the `k` result need not equal
  selecting `k + m` directly.
- gap: this closed counterexample does not characterize every false
  relation between selection bounds.
- controls: `v_widen_short` and `v_least_two` establish the two distinct
  endpoints; the refusal is not used as falsity evidence.
- why: the first `least_k 1` discards `2`, so a later `least_k 2`
  cannot recover it.

```ken
import Algorithm.Optimization.Argmin (least_k)
import Data.Numeric.Nat.Arithmetic (add)

const one : Nat = Suc Zero
const two : Nat = Suc one

fn identity_cost (x : Nat) : Nat = x

const input : List Nat = Cons Nat one (Cons Nat two (Nil Nat))

theorem v_least_two
    : Equal (List Nat) (least_k Nat identity_cost (add one one) input)
        (Cons Nat one (Cons Nat two (Nil Nat))) =
  Refl

theorem v_widen_short
    : Equal
        (List Nat)
        (least_k Nat identity_cost (add one one)
          (least_k Nat identity_cost one input))
        (Cons Nat one (Nil Nat)) =
  Refl

theorem x_swapped_nesting
    : Equal
        (List Nat)
        (least_k Nat identity_cost (add one one)
          (least_k Nat identity_cost one input))
        (least_k Nat identity_cost (add one one) input) =
  Refl
```

## Equal-cost tie controls

### `stdlib/optimization/least-k-shortlist-equal-cost-tie`

- promise class: durable invariant.
- spec: §4.10 and §4.5.
- given: candidates `A, B, C, D` with costs `2, 1, 2, 3`,
  respectively, and `k = 2`, `m = 1`.
- expect: the whole block accepts, including the stable three-item
  shortlist, its narrowing to two, and the public-law application.
- measured: AC-0 observed the three-item result `[B, A, C]` and the
  narrowed result `[B, A]`.
- claimed: the public law preserves earliest tied candidates when a
  shortlist is narrowed.
- gap: this fixture does not characterize stability for every carrier,
  cost function, or input.
- why: `A` and `C` tie at cost two and straddle the `k = 2` cutoff;
  stable sorting keeps `A` before `C`.

```ken
import Algorithm.Optimization.Argmin (least_k, least_k_shortlist)
import Data.Numeric.Nat.Arithmetic (add)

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

const input : List Candidate =
  Cons Candidate A
    (Cons Candidate B
      (Cons Candidate C (Cons Candidate D (Nil Candidate))))

theorem v_shortlist
    : Equal
        (List Candidate)
        (least_k Candidate seed_cost (add two one) input)
        (Cons Candidate B (Cons Candidate A (Cons Candidate C (Nil Candidate)))) =
  Refl

theorem v_narrowed
    : Equal
        (List Candidate)
        (least_k Candidate seed_cost two
          (least_k Candidate seed_cost (add two one) input))
        (Cons Candidate B (Cons Candidate A (Nil Candidate))) =
  Refl

theorem c_law_tie
    : Equal
        (List Candidate)
        (least_k Candidate seed_cost two
          (least_k Candidate seed_cost (add two one) input))
        (least_k Candidate seed_cost two input) =
  least_k_shortlist Candidate seed_cost two one input
```

## Incorrect tied narrowing

### `stdlib/optimization/least-k-shortlist-tie-order-refuses`

- promise class: durable invariant.
- spec: §4.10.
- given: a fresh accepted copy of the equal-cost fixture above,
  followed only by the false `x_tie_later` theorem.
- expect: the prefix accepts, and `x_tie_later` refuses at its own
  `Refl` with `E0038` (`ElabError::TypeMismatch`), reason text
  “Refl expects an `Eq`-shaped goal”.
- measured: `v_narrowed` gives `[B, A]` while `x_tie_later` claims
  `[B, C]`; AC-0 observed refusal at the twin's final `Refl`.
- claimed: narrowing the stable shortlist does not return the last tied
  candidate in place of the earlier one.
- gap: one tied fixture does not characterize every unstable ordering.
- controls: `v_shortlist` fixes the order before narrowing,
  `v_narrowed` fixes the actual two-item result, and `c_law_tie`
  applies the public law on the same fixture.
- why: stable sorting preserves `A` before `C`; the false result
  substitutes `C` for `A`.

```ken
import Algorithm.Optimization.Argmin (least_k, least_k_shortlist)
import Data.Numeric.Nat.Arithmetic (add)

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

const input : List Candidate =
  Cons Candidate A
    (Cons Candidate B
      (Cons Candidate C (Cons Candidate D (Nil Candidate))))

theorem v_shortlist
    : Equal
        (List Candidate)
        (least_k Candidate seed_cost (add two one) input)
        (Cons Candidate B (Cons Candidate A (Cons Candidate C (Nil Candidate)))) =
  Refl

theorem v_narrowed
    : Equal
        (List Candidate)
        (least_k Candidate seed_cost two
          (least_k Candidate seed_cost (add two one) input))
        (Cons Candidate B (Cons Candidate A (Nil Candidate))) =
  Refl

theorem c_law_tie
    : Equal
        (List Candidate)
        (least_k Candidate seed_cost two
          (least_k Candidate seed_cost (add two one) input))
        (least_k Candidate seed_cost two input) =
  least_k_shortlist Candidate seed_cost two one input

theorem x_tie_later
    : Equal
        (List Candidate)
        (least_k Candidate seed_cost two
          (least_k Candidate seed_cost (add two one) input))
        (Cons Candidate B (Cons Candidate C (Nil Candidate))) =
  Refl
```

## Evidence boundary and provenance

The AC-0 scratch checks are design evidence, not execution of this
Markdown seed or an assembled package test. These cases are authored
expectations; the official conformance runner has not run them. No CV
tests or builds, CI, publication, or landing are claimed here.

Seed provenance: no reference implementations were consulted, and there
was no copyleft contact. The expectations are grounded in `/spec` §4.10,
§4.5, and Architect AC-0 `evt_4v7m17epkxbn6`.
