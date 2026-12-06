# Greatest-k prefixes across selection bounds

Format: `../../README.md`.
Spec: `spec/50-stdlib/72-optimization.md` §5.4.
Frame: `SPEC-OPTIMIZATION-GREATEST-K-PREFIX`.
Architect AC-0: `evt_dtjqfczfrsjm`.
Authoring base: `20695985e3da93ead15c4eb44907b8fbf4d23b15`.

Status: authored expectations, not executed by CV. This seed checks the open
public law and the finite prefix relation at `k = 2`, `m = 1`, including two
false relations on fresh accepted prefixes. The finite fixture does not
verify the generic proof body or characterize every cost function and input.

The closed fixture uses distinct candidates `A`, `B`, `C`, and `D` with
costs `2`, `1`, `2`, and `3` in input order. The tied `A`, `C` candidates
straddle the cutoff. Stable descending cost order is `[D, A, C, B]`; no
candidate equality or order instance is declared.

## Accepted open law and closed prefix

This is the complete accepted prefix used by both false twins below. Each
twin is appended alone to a fresh copy of this prefix.

```ken
import Algorithm.Optimization.Argmin (greatest_k, greatest_k_prefix)
import Data.Collections.Derived (take, reverse)
import Data.Numeric.Nat.Arithmetic (add)

theorem greatest_k_prefix_open
      (a : Type) (cost : a → Nat) (k : Nat) (m : Nat) (xs : List a)
    : Equal (List a) (greatest_k a cost k xs) (take a k (greatest_k a cost (add k m) xs)) =
  greatest_k_prefix a cost k m xs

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
  Cons Candidate A (Cons Candidate B (Cons Candidate C (Cons Candidate D (Nil Candidate))))

fn last_two (xs : List Candidate) : List Candidate =
  reverse Candidate (take Candidate two (reverse Candidate xs))

theorem v_greatest_two
    : Equal (List Candidate) (greatest_k Candidate seed_cost two input)
        (Cons Candidate D (Cons Candidate A (Nil Candidate))) =
  Refl

theorem v_greatest_three
    : Equal (List Candidate) (greatest_k Candidate seed_cost (add two one) input)
        (Cons Candidate D (Cons Candidate A (Cons Candidate C (Nil Candidate)))) =
  Refl

theorem v_last_two_of_three
    : Equal (List Candidate) (last_two (greatest_k Candidate seed_cost (add two one) input))
        (Cons Candidate A (Cons Candidate C (Nil Candidate))) =
  Refl

theorem c_closed_prefix
    : Equal (List Candidate) (greatest_k Candidate seed_cost two input)
        (take Candidate two (greatest_k Candidate seed_cost (add two one) input)) =
  Refl

theorem c_law_prefix
    : Equal (List Candidate) (greatest_k Candidate seed_cost two input)
        (take Candidate two (greatest_k Candidate seed_cost (add two one) input)) =
  greatest_k_prefix Candidate seed_cost two one input
```

### stdlib/optimization/greatest-k-prefix-open-law

- spec: §5.4, `greatest_k_prefix`.
- promise class: durable invariant.
- given: the accepted prefix above, with `a`, `cost`, `k`, `m`, and `xs`
  open in `greatest_k_prefix_open`.
- expect: the open law application accepts.
- measured: Architect AC-0 reports the open application accepted in scratch;
  it did not execute this seed fence.
- claimed: clients can apply the public prefix law at arbitrary carrier,
  cost, bounds, and input list.
- gap: applying the public theorem does not verify its generic proof body.
- why: all five binders remain open, so the closed fixture cannot establish
  this application by computation.

### stdlib/optimization/greatest-k-prefix-closed-control

- spec: §5.4 and §5.2, the closed prefix instance.
- promise class: durable invariant.
- given: the accepted prefix above, with the four distinct candidates, their
  costs, and input order as shown.
- expect: the full block accepts. `v_greatest_two` is `[D, A]`,
  `v_greatest_three` is `[D, A, C]`, and `v_last_two_of_three` is `[A, C]`.
  Both sides of `c_closed_prefix` are `[D, A]`; `c_law_prefix` also
  accepts by applying `greatest_k_prefix`.
- measured: Architect AC-0 reports the accepted values and both prefix
  claims accepted by `Refl` or the public law in scratch; it did not execute
  this seed fence.
- claimed: the first two candidates selected at bound `k` are the first
  `k` of the selection at bound `k + m` for this fixture.
- gap: this closed instance does not establish the generic law for all
  costs, bounds, or inputs.
- controls: the cost-2 tie has `A` before `C` in input order. The values
  fix the narrower, wider, and wider-tail lists independently.
- why: stable descending cost order is `[D, A, C, B]`; taking two from
  the wider result gives the same `[D, A]` as the narrower result.

## Refuse equality with the whole wider list

This is a fresh copy of the accepted prefix above with only `x_same_list`
appended in its own source fence.

```ken
import Algorithm.Optimization.Argmin (greatest_k, greatest_k_prefix)
import Data.Collections.Derived (take, reverse)
import Data.Numeric.Nat.Arithmetic (add)

theorem greatest_k_prefix_open
      (a : Type) (cost : a → Nat) (k : Nat) (m : Nat) (xs : List a)
    : Equal (List a) (greatest_k a cost k xs) (take a k (greatest_k a cost (add k m) xs)) =
  greatest_k_prefix a cost k m xs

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
  Cons Candidate A (Cons Candidate B (Cons Candidate C (Cons Candidate D (Nil Candidate))))

fn last_two (xs : List Candidate) : List Candidate =
  reverse Candidate (take Candidate two (reverse Candidate xs))

theorem v_greatest_two
    : Equal (List Candidate) (greatest_k Candidate seed_cost two input)
        (Cons Candidate D (Cons Candidate A (Nil Candidate))) =
  Refl

theorem v_greatest_three
    : Equal (List Candidate) (greatest_k Candidate seed_cost (add two one) input)
        (Cons Candidate D (Cons Candidate A (Cons Candidate C (Nil Candidate)))) =
  Refl

theorem v_last_two_of_three
    : Equal (List Candidate) (last_two (greatest_k Candidate seed_cost (add two one) input))
        (Cons Candidate A (Cons Candidate C (Nil Candidate))) =
  Refl

theorem c_closed_prefix
    : Equal (List Candidate) (greatest_k Candidate seed_cost two input)
        (take Candidate two (greatest_k Candidate seed_cost (add two one) input)) =
  Refl

theorem c_law_prefix
    : Equal (List Candidate) (greatest_k Candidate seed_cost two input)
        (take Candidate two (greatest_k Candidate seed_cost (add two one) input)) =
  greatest_k_prefix Candidate seed_cost two one input

theorem x_same_list : Equal (List Candidate) (greatest_k Candidate seed_cost two input) (greatest_k Candidate seed_cost (add two one) input) = Refl
```

### stdlib/optimization/greatest-k-prefix-reject-whole-wider-list

- spec: §5.4, distinguishing the first `k` results from the full wider
  result.
- promise class: durable invariant.
- given: the fresh accepted prefix, followed by `x_same_list` alone at
  `k = 2`, `m = 1`.
- expect: the prefix accepts; `x_same_list` is refused with
  `ElabError::TypeMismatch` at its own `Refl`. Do not pin an exact message,
  span, or `GlobalId`.
- measured: Architect AC-0 reports the refusal at the twin's own `Refl`
  with elaborator `TypeMismatch`; it did not execute this seed fence.
- claimed: the narrower result need not equal the whole wider result.
- gap: this one fixture does not characterize every false relation between
  selection bounds.
- controls: `v_greatest_two`, `v_greatest_three`, and `c_closed_prefix`
  fix the values on the same input; `c_law_prefix` applies the public law.
- why: `[D, A]` is not `[D, A, C]`. The refusal is grounded in the
  differing values, not in a restriction on `Refl`.

## Refuse equality with the last two of the wider list

This is another fresh copy of the accepted prefix above with only
`x_last_two` appended in its own source fence.

```ken
import Algorithm.Optimization.Argmin (greatest_k, greatest_k_prefix)
import Data.Collections.Derived (take, reverse)
import Data.Numeric.Nat.Arithmetic (add)

theorem greatest_k_prefix_open
      (a : Type) (cost : a → Nat) (k : Nat) (m : Nat) (xs : List a)
    : Equal (List a) (greatest_k a cost k xs) (take a k (greatest_k a cost (add k m) xs)) =
  greatest_k_prefix a cost k m xs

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
  Cons Candidate A (Cons Candidate B (Cons Candidate C (Cons Candidate D (Nil Candidate))))

fn last_two (xs : List Candidate) : List Candidate =
  reverse Candidate (take Candidate two (reverse Candidate xs))

theorem v_greatest_two
    : Equal (List Candidate) (greatest_k Candidate seed_cost two input)
        (Cons Candidate D (Cons Candidate A (Nil Candidate))) =
  Refl

theorem v_greatest_three
    : Equal (List Candidate) (greatest_k Candidate seed_cost (add two one) input)
        (Cons Candidate D (Cons Candidate A (Cons Candidate C (Nil Candidate)))) =
  Refl

theorem v_last_two_of_three
    : Equal (List Candidate) (last_two (greatest_k Candidate seed_cost (add two one) input))
        (Cons Candidate A (Cons Candidate C (Nil Candidate))) =
  Refl

theorem c_closed_prefix
    : Equal (List Candidate) (greatest_k Candidate seed_cost two input)
        (take Candidate two (greatest_k Candidate seed_cost (add two one) input)) =
  Refl

theorem c_law_prefix
    : Equal (List Candidate) (greatest_k Candidate seed_cost two input)
        (take Candidate two (greatest_k Candidate seed_cost (add two one) input)) =
  greatest_k_prefix Candidate seed_cost two one input

theorem x_last_two : Equal (List Candidate) (greatest_k Candidate seed_cost two input) (last_two (greatest_k Candidate seed_cost (add two one) input)) = Refl
```

### stdlib/optimization/greatest-k-prefix-reject-wider-tail

- spec: §5.4, distinguishing the first `k` results from the last `k`
  results of the wider selection.
- promise class: durable invariant.
- given: the fresh accepted prefix, followed by `x_last_two` alone at
  `k = 2`, `m = 1`.
- expect: the prefix accepts; `x_last_two` is refused with
  `ElabError::TypeMismatch` at its own `Refl`. Do not pin an exact message,
  span, or `GlobalId`.
- measured: Architect AC-0 reports the refusal at the twin's own `Refl`
  with elaborator `TypeMismatch`; it did not execute this seed fence.
- claimed: the narrower result need not equal the last two entries of
  the wider result.
- gap: this one fixture does not characterize every false prefix/suffix
  relation.
- controls: `v_greatest_two` and `v_last_two_of_three` fix each side's
  values; `c_closed_prefix` checks the correct prefix, and `c_law_prefix`
  applies the public law.
- why: `[D, A]` is not `[A, C]`. The cost-2 tie at the cut keeps `A`
  before `C` in the stable order.

## Evidence boundary and provenance

Architect AC-0 reports the open law application, accepted closed controls,
and both false twins checked in scratch on `ddee00d42`. Those checks are
not execution of this CV-authored seed or the official conformance runner.
AC-0 reports the two twin refusals as elaborator `TypeMismatch` at their own
`Refl`; the observed reason text is not a seed requirement. Bare open `Refl`
and `Proved` probes are not encoded as refusal cases. No execution of these
seed fences by CV, official conformance run, CI, publication, or landing is
claimed.

Provenance: first-party Ken materials only—the Steward frame, Spec child
`d657ed8f894e4b27084a4a352453faf33ef09a5d`, Architect AC-0
`evt_dtjqfczfrsjm`, the existing optimization catalog and seeds, and first
principles. No external references, `local/refs`, or copyleft material were
consulted.
