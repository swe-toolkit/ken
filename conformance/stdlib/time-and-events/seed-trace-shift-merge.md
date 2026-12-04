# Shifting distributes over merging traces — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/69-time-and-events.md` §31, in Spec child
`b2edc51b4cf1916c23fea9dfc0ae69565abf6454`.
Architect AC-0: `evt_71rzmebtk7rwm`.

Status: authored expectations, not executed by CV. This seed targets the
public §31 contract; it does not verify the generic proof body. CV ran no
tests or official conformance runner. No CI, publication, or landing is
claimed.

## Accepted prefix

The open client applies `trace_shift_merge` with all four inputs open.
Closed controls observe the specified shifted merge, the one-sided
counterexample, zero shift, and left-first ties.

```ken
import Data.Time.EventTrace (Event, MkEvent, trace_merge, trace_shift, trace_shift_merge)

const zero : Nat = Zero
const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two

theorem open_shift_merge
      (p : Type) (k : Nat) (xs : List (Event p)) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge p xs ys))
        (trace_merge p (trace_shift p k xs) (trace_shift p k ys)) =
  trace_shift_merge p k xs ys

const x0 : Event Bool = MkEvent Bool zero True
const y1 : Event Bool = MkEvent Bool one False
const closed_xs : List (Event Bool) = Cons (Event Bool) x0 (Nil (Event Bool))
const closed_ys : List (Event Bool) = Cons (Event Bool) y1 (Nil (Event Bool))

const shifted_merge_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool two True)
    (Cons (Event Bool) (MkEvent Bool three False) (Nil (Event Bool)))

const one_sided_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool one False)
    (Cons (Event Bool) (MkEvent Bool two True) (Nil (Event Bool)))

theorem shifted_merge_closed
    : Equal
        (List (Event Bool))
        (trace_shift Bool two (trace_merge Bool closed_xs closed_ys))
        shifted_merge_expected =
  Refl

theorem one_sided_shift_closed
    : Equal
        (List (Event Bool))
        (trace_merge Bool (trace_shift Bool two closed_xs) closed_ys)
        one_sided_expected =
  Refl

theorem zero_shift_same
    : Equal
        (List (Event Bool))
        (trace_shift Bool Zero (trace_merge Bool closed_xs closed_ys))
        (trace_merge Bool (trace_shift Bool Zero closed_xs) closed_ys) =
  Refl

const tie_left : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool one True) (Nil (Event Bool))
const tie_right : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool one False) (Nil (Event Bool))
const tie_shifted_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool three True)
    (Cons (Event Bool) (MkEvent Bool three False) (Nil (Event Bool)))

theorem shift_merge_tie_keeps_left_first
    : Equal
        (List (Event Bool))
        (trace_shift Bool two (trace_merge Bool tie_left tie_right))
        tie_shifted_expected =
  Refl
```

### `stdlib/time-and-events/trace-shift-merge-open-law`

- spec: §31, `trace_shift_merge`.
- promise class: durable invariant.
- given: the complete accepted prefix above, with `p`, `k`, `xs`, and
  `ys` open in `open_shift_merge`.
- expect: accept the prefix, including the public-law application.
- measured: Architect AC-0 reports its corresponding accepted open
  client in the scratch prefix; it did not execute this seed fence.
- claimed: clients can apply the law without premises, including for
  unordered traces and zero shifts.
- gap: this client does not verify the generic theorem's proof body.
- why: all four inputs remain open, so the application does not rely on
  a closed computation.

### `stdlib/time-and-events/trace-shift-merge-closed-controls`

- spec: §31, `trace_shift_merge` and its tie behavior.
- promise class: durable invariant.
- given: `closed_xs = [(0, True)]`, `closed_ys = [(1, False)]`, and
  `two = 2`; the tie inputs both have time 1 and distinct payloads.
- expect: accept all four closed controls. The shifted merge is
  `[(2, True), (3, False)]`; shifting only `closed_xs` before merging
  gives `[(1, False), (2, True)]`; the zero-shift equality accepts; and
  the shifted tie output is `[(3, True), (3, False)]`.
- measured: Architect AC-0 reports these closed outcomes in scratch;
  it did not execute this seed fence.
- claimed: shifting preserves the merge result, while shifting only one
  input is not generally equivalent; ties retain the left event first.
- gap: these finite controls do not establish the generic law.
- why: the nonzero one-sided pair separates the false twin, while the
  zero-shift and tie cases cover the contract's boundary behavior.

## Isolated refused claims

For each case, start from a fresh copy of the complete accepted prefix
above and append only its shown theorem. Pin the refusal class, not
message text, identifiers, spans, or source location.

### `stdlib/time-and-events/trace-shift-merge-open-refl-refused`

- spec: §31, `trace_shift_merge`.
- promise class: durable invariant.
- given: a fresh accepted prefix and the open law goal proved by `Refl`.
- expect: refuse as `TypeMismatch`.
- measured: Architect AC-0 reports this refusal class in scratch; the
  seed fence itself was not executed.
- claimed: the open law application is not a definitional equality.
- gap: this proof-form refusal does not establish the generic law.
- why: the open merge and shift do not reduce to convertible lists.

```ken
theorem open_shift_merge_refl
      (p : Type) (k : Nat) (xs : List (Event p)) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge p xs ys))
        (trace_merge p (trace_shift p k xs) (trace_shift p k ys)) =
  Refl
```

### `stdlib/time-and-events/trace-shift-merge-open-proved-refused`

- spec: §31, `trace_shift_merge`.
- promise class: durable invariant.
- given: a fresh accepted prefix and the open law goal proved by
  `Proved`.
- expect: refuse as `KernelRejected`.
- measured: Architect AC-0 reports this refusal class in scratch; the
  seed fence itself was not executed.
- claimed: an open law client uses the checked public theorem.
- gap: this proof-form refusal does not establish the generic law.
- why: the open goal is not discharged by this bare proof form.

```ken
theorem open_shift_merge_proved
      (p : Type) (k : Nat) (xs : List (Event p)) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge p xs ys))
        (trace_merge p (trace_shift p k xs) (trace_shift p k ys)) =
  Proved
```

### `stdlib/time-and-events/trace-shift-merge-one-sided-open-law-refused`

- spec: §31, `trace_shift_merge`.
- promise class: durable invariant.
- given: a fresh accepted prefix and the open one-sided-shift twin
  proved by the public law.
- expect: refuse as `KernelRejected`.
- measured: Architect AC-0 reports this refusal class in scratch; the
  seed fence itself was not executed.
- claimed: both inputs must be shifted before merging.
- gap: the open refusal does not by itself exhibit a concrete
  counterexample.
- why: the law's right side shifts `ys`, while the twin leaves it
  unchanged.

```ken
theorem open_one_sided_shift_twin_by_law
      (p : Type) (k : Nat) (xs : List (Event p)) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge p xs ys))
        (trace_merge p (trace_shift p k xs) ys) =
  trace_shift_merge p k xs ys
```

### `stdlib/time-and-events/trace-shift-merge-one-sided-open-refl-refused`

- spec: §31, `trace_shift_merge`.
- promise class: durable invariant.
- given: a fresh accepted prefix and the open one-sided-shift twin
  proved by `Refl`.
- expect: refuse as `TypeMismatch`.
- measured: Architect AC-0 reports this refusal class in scratch; the
  seed fence itself was not executed.
- claimed: shifting only `xs` is not the general law.
- gap: the open refusal does not by itself exhibit a concrete
  counterexample.
- why: the open twin is not convertible to the shifted-merge result.

```ken
theorem open_one_sided_shift_twin_refl
      (p : Type) (k : Nat) (xs : List (Event p)) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge p xs ys))
        (trace_merge p (trace_shift p k xs) ys) =
  Refl
```

### `stdlib/time-and-events/trace-shift-merge-one-sided-open-proved-refused`

- spec: §31, `trace_shift_merge`.
- promise class: durable invariant.
- given: a fresh accepted prefix and the open one-sided-shift twin
  proved by `Proved`.
- expect: refuse as `KernelRejected`.
- measured: Architect AC-0 reports this refusal class in scratch; the
  seed fence itself was not executed.
- claimed: shifting only `xs` is not the general law.
- gap: the open refusal does not by itself exhibit a concrete
  counterexample.
- why: the open goal needs the two-shift law, not a bare proof form.

```ken
theorem open_one_sided_shift_twin_proved
      (p : Type) (k : Nat) (xs : List (Event p)) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge p xs ys))
        (trace_merge p (trace_shift p k xs) ys) =
  Proved
```

### `stdlib/time-and-events/trace-shift-merge-one-sided-closed-refl-refused`

- spec: §31, `trace_shift_merge`.
- promise class: durable invariant.
- given: a fresh accepted prefix with `closed_xs`, `closed_ys`, and
  `two`, followed by the one-sided twin proved by `Refl`.
- expect: refuse as `TypeMismatch`.
- measured: Architect AC-0 reports this refusal class in scratch; the
  seed fence itself was not executed.
- claimed: shifting only `closed_xs` does not preserve this merge.
- gap: this concrete pair does not characterize all traces or shifts.
- why: the shifted merge is `[(2, True), (3, False)]`, but the
  one-sided result is `[(1, False), (2, True)]`.

```ken
theorem closed_one_sided_shift_twin_refl
    : Equal
        (List (Event Bool))
        (trace_shift Bool two (trace_merge Bool closed_xs closed_ys))
        (trace_merge Bool (trace_shift Bool two closed_xs) closed_ys) =
  Refl
```

### `stdlib/time-and-events/trace-shift-merge-one-sided-closed-proved-refused`

- spec: §31, `trace_shift_merge`.
- promise class: durable invariant.
- given: a fresh accepted prefix with `closed_xs`, `closed_ys`, and
  `two`, followed by the one-sided twin proved by `Proved`.
- expect: refuse as `KernelRejected`.
- measured: Architect AC-0 reports this refusal class in scratch; the
  seed fence itself was not executed.
- claimed: shifting only `closed_xs` does not preserve this merge.
- gap: this concrete pair does not characterize all traces or shifts.
- why: the concrete list results differ, rather than merely their
  lengths or members.

```ken
theorem closed_one_sided_shift_twin_proved
    : Equal
        (List (Event Bool))
        (trace_shift Bool two (trace_merge Bool closed_xs closed_ys))
        (trace_merge Bool (trace_shift Bool two closed_xs) closed_ys) =
  Proved
```

## Evidence boundary and provenance

Architect AC-0 reports the corresponding accepted prefix and refusal
classes from scratch on `c194ab23c`. Those observations are not execution
of these seed fences, an assembled AC-T, or the official conformance
runner. The cases are authored expectations only; CV ran no tests or
`ken check` on this child. No CI, publication, or landing is claimed.

Provenance: first-party Ken Spec child
`b2edc51b4cf1916c23fea9dfc0ae69565abf6454`, Architect AC-0
`evt_71rzmebtk7rwm`, and first-principles list and arithmetic checks.
No external references, `local/refs`, or copyleft material were
consulted.
