# Shifting distributes over merging a batch of traces

Format: `../../README.md`.
Spec: `spec/50-stdlib/69-time-and-events.md` §32, in Spec child
`234dde700134cb403f547f5f0edaf947882a167d`.
Frame: `SPEC-TIME-TRACE-SHIFT-MERGE-ALL`.
Architect AC-0: `evt_242vx4nx9w5rk`.
Authoring base: `622aa86e10bc44f733e1b683b9196dfa42557a3d`.

Status: authored expectations, not executed by CV. This seed checks the
public batch-shift law and selected closed values; it does not verify the
generic proof body. CV ran no tests, `ken check`, or seed fences. No
assembled AC-T, official conformance, CI, publication, or landing is
claimed.

## Accepted prefix

The open client applies the public law with `p`, `k`, and `traces` all open.
The closed controls use `t0 = [(0, True)]`, `t1 = [(1, False)]`, batch
`[t0, t1]`, and offset `2`. Each nonempty list value and equality below
uses `Refl`; the empty-batch control applies the public law.

```ken
import Data.Collections.Derived (map)
import Data.Time.EventTrace
  (Event, MkEvent, trace_merge_all, trace_shift, trace_shift_merge_all)

theorem open_trace_shift_merge_all
      (p : Type) (k : Nat) (traces : List (List (Event p)))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge_all p traces))
        (trace_merge_all p (map (List (Event p)) (List (Event p)) (trace_shift p k) traces)) =
  trace_shift_merge_all p k traces

const two : Nat = Suc (Suc Zero)
const three : Nat = Suc two

const t0 : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool Zero True) (Nil (Event Bool))
const t1 : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool (Suc Zero) False) (Nil (Event Bool))
const rest_batch : List (List (Event Bool)) =
  Cons (List (Event Bool)) t1 (Nil (List (Event Bool)))
const batch : List (List (Event Bool)) =
  Cons (List (Event Bool)) t0 rest_batch
const empty_batch : List (List (Event Bool)) =
  Nil (List (Event Bool))

const shifted_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool two True)
    (Cons (Event Bool) (MkEvent Bool three False) (Nil (Event Bool)))
const one_sided_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool (Suc Zero) False)
    (Cons (Event Bool) (MkEvent Bool two True) (Nil (Event Bool)))

theorem shifted_batch_merge_value
    : Equal (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool batch))
        shifted_expected =
  Refl

theorem mapped_batch_merge_value
    : Equal (List (Event Bool))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool two) batch))
        shifted_expected =
  Refl

theorem one_sided_merge_value
    : Equal (List (Event Bool))
        (trace_merge_all Bool
          (Cons (List (Event Bool)) (trace_shift Bool two t0) rest_batch))
        one_sided_expected =
  Refl

theorem zero_shift_same
    : Equal (List (Event Bool))
        (trace_shift Bool Zero (trace_merge_all Bool batch))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool Zero) batch)) =
  Refl

theorem closed_batch_law
    : Equal (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool batch))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool two) batch)) =
  trace_shift_merge_all Bool two batch

theorem empty_batch_law_control
    : Equal (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool empty_batch))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool two) empty_batch)) =
  trace_shift_merge_all Bool two empty_batch
```

### `stdlib/time-and-events/trace-shift-merge-all-open-law`

- spec: §32, `trace_shift_merge_all`.
- promise class: durable invariant.
- given: the accepted prefix above, with `p`, `k`, and `traces` open in
  `open_trace_shift_merge_all`.
- expect: accept the open public-law application.
- measured: Architect AC-0 reports its corresponding open application
  accepted in scratch; it did not execute this seed fence.
- claimed: the public law applies to every batch and offset without a
  premise.
- gap: this client does not verify the generic proof body.
- why: all three arguments remain open, so the case does not rely on
  closed computation.

### `stdlib/time-and-events/trace-shift-merge-all-closed-controls`

- spec: §32, `trace_shift_merge_all`.
- promise class: durable invariant.
- given: the accepted prefix with `batch = [t0, t1]`, `two = 2`, and
  `empty_batch = []`.
- expect: accept the shifted batch and mapped-batch results
  `[(2, True), (3, False)]`, the one-sided merge value
  `[(1, False), (2, True)]`, the zero-offset equality, and the closed
  law application. These nonempty value/equality rows use `Refl`, not
  `Proved`. The empty-batch control uses the public law, not `Refl`.
- measured: Architect AC-0 reports these controls accepted in scratch;
  it did not execute this seed fence.
- claimed: shifting the full batch preserves the merge result, while
  shifting only its first trace changes this fixture's result. At zero
  offset the routes agree, and the law covers an empty batch.
- gap: these finite controls do not establish the generic law.
- why: the nonempty `Refl` rows ground the values and provide the same-
  terminal positive control for the closed false twin. The empty list
  uses a law application because D0 found `Refl` refuses even `Nil = Nil`.

## Refuse the closed one-sided claim

Append only the false theorem below to a fresh copy of the complete
accepted prefix. Its `Refl` terminal is paired with the accepted
`shifted_batch_merge_value` row, which uses the same terminal.

```ken
import Data.Collections.Derived (map)
import Data.Time.EventTrace
  (Event, MkEvent, trace_merge_all, trace_shift, trace_shift_merge_all)

theorem open_trace_shift_merge_all
      (p : Type) (k : Nat) (traces : List (List (Event p)))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge_all p traces))
        (trace_merge_all p (map (List (Event p)) (List (Event p)) (trace_shift p k) traces)) =
  trace_shift_merge_all p k traces

const two : Nat = Suc (Suc Zero)
const three : Nat = Suc two

const t0 : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool Zero True) (Nil (Event Bool))
const t1 : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool (Suc Zero) False) (Nil (Event Bool))
const rest_batch : List (List (Event Bool)) =
  Cons (List (Event Bool)) t1 (Nil (List (Event Bool)))
const batch : List (List (Event Bool)) =
  Cons (List (Event Bool)) t0 rest_batch
const empty_batch : List (List (Event Bool)) =
  Nil (List (Event Bool))

const shifted_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool two True)
    (Cons (Event Bool) (MkEvent Bool three False) (Nil (Event Bool)))
const one_sided_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool (Suc Zero) False)
    (Cons (Event Bool) (MkEvent Bool two True) (Nil (Event Bool)))

theorem shifted_batch_merge_value
    : Equal (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool batch))
        shifted_expected =
  Refl

theorem mapped_batch_merge_value
    : Equal (List (Event Bool))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool two) batch))
        shifted_expected =
  Refl

theorem one_sided_merge_value
    : Equal (List (Event Bool))
        (trace_merge_all Bool
          (Cons (List (Event Bool)) (trace_shift Bool two t0) rest_batch))
        one_sided_expected =
  Refl

theorem zero_shift_same
    : Equal (List (Event Bool))
        (trace_shift Bool Zero (trace_merge_all Bool batch))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool Zero) batch)) =
  Refl

theorem closed_batch_law
    : Equal (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool batch))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool two) batch)) =
  trace_shift_merge_all Bool two batch

theorem empty_batch_law_control
    : Equal (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool empty_batch))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool two) empty_batch)) =
  trace_shift_merge_all Bool two empty_batch

theorem closed_one_sided_twin
    : Equal (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool batch))
        (trace_merge_all Bool
          (Cons (List (Event Bool)) (trace_shift Bool two t0) rest_batch)) =
  Refl
```

### `stdlib/time-and-events/trace-shift-merge-all-one-sided-closed`

- spec: §32, the closed one-sided counterexample.
- promise class: durable invariant.
- given: a fresh accepted prefix followed by `closed_one_sided_twin`
  alone.
- expect: refuse within this theorem's declaration. Do not pin a
  diagnostic class or message; the accepted same-terminal control is the
  discriminator.
- measured: Architect AC-0 reports the false one-sided equation refused
  by `Refl` in scratch; it did not execute this seed fence.
- claimed: shifting only the first trace does not preserve the merged
  batch result in general.
- gap: this finite counterexample does not characterize all batches or
  offsets.
- why: the shifted full batch is `[(2, True), (3, False)]`, while the
  one-sided merge is `[(1, False), (2, True)]`.

## Refuse the open first-trace-only law application

Append only the false theorem below to another fresh copy of the complete
accepted prefix. The open binders include the head trace and the remaining
batch; the claimed result shifts only the head.

```ken
import Data.Collections.Derived (map)
import Data.Time.EventTrace
  (Event, MkEvent, trace_merge_all, trace_shift, trace_shift_merge_all)

theorem open_trace_shift_merge_all
      (p : Type) (k : Nat) (traces : List (List (Event p)))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge_all p traces))
        (trace_merge_all p (map (List (Event p)) (List (Event p)) (trace_shift p k) traces)) =
  trace_shift_merge_all p k traces

const two : Nat = Suc (Suc Zero)
const three : Nat = Suc two

const t0 : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool Zero True) (Nil (Event Bool))
const t1 : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool (Suc Zero) False) (Nil (Event Bool))
const rest_batch : List (List (Event Bool)) =
  Cons (List (Event Bool)) t1 (Nil (List (Event Bool)))
const batch : List (List (Event Bool)) =
  Cons (List (Event Bool)) t0 rest_batch
const empty_batch : List (List (Event Bool)) =
  Nil (List (Event Bool))

const shifted_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool two True)
    (Cons (Event Bool) (MkEvent Bool three False) (Nil (Event Bool)))
const one_sided_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool (Suc Zero) False)
    (Cons (Event Bool) (MkEvent Bool two True) (Nil (Event Bool)))

theorem shifted_batch_merge_value
    : Equal (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool batch))
        shifted_expected =
  Refl

theorem mapped_batch_merge_value
    : Equal (List (Event Bool))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool two) batch))
        shifted_expected =
  Refl

theorem one_sided_merge_value
    : Equal (List (Event Bool))
        (trace_merge_all Bool
          (Cons (List (Event Bool)) (trace_shift Bool two t0) rest_batch))
        one_sided_expected =
  Refl

theorem zero_shift_same
    : Equal (List (Event Bool))
        (trace_shift Bool Zero (trace_merge_all Bool batch))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool Zero) batch)) =
  Refl

theorem closed_batch_law
    : Equal (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool batch))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool two) batch)) =
  trace_shift_merge_all Bool two batch

theorem empty_batch_law_control
    : Equal (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool empty_batch))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool two) empty_batch)) =
  trace_shift_merge_all Bool two empty_batch

theorem open_first_trace_twin
      (p : Type) (k : Nat) (t : List (Event p))
      (rest : List (List (Event p)))
    : Equal
        (List (Event p))
        (trace_shift p k
          (trace_merge_all p (Cons (List (Event p)) t rest)))
        (trace_merge_all p
          (Cons (List (Event p)) (trace_shift p k t) rest)) =
  trace_shift_merge_all p k (Cons (List (Event p)) t rest)
```

### `stdlib/time-and-events/trace-shift-merge-all-one-sided-open`

- spec: §32, the open first-trace-only counterexample.
- promise class: durable invariant.
- given: a fresh accepted prefix followed by `open_first_trace_twin`
  alone.
- expect: refuse with `KernelRejected(TypeMismatch)` within this
  theorem's declaration. Do not pin a message, exact span, or `GlobalId`.
- measured: Architect AC-0 reports this open law application refused in
  scratch with `KernelRejected(TypeMismatch)` in its declaration; it did
  not execute this seed fence.
- claimed: the public batch law does not establish that shifting only
  the first trace preserves the merged result.
- gap: this open refusal does not replace the finite closed
  counterexample.
- why: the public law shifts every trace in the batch, while this
  application shifts only the head trace.

## Refuse the wrong closed value

Append only the false theorem below to a third fresh copy of the complete
accepted prefix. It uses the same `Refl` terminal as the accepted
`shifted_batch_merge_value` control.

```ken
import Data.Collections.Derived (map)
import Data.Time.EventTrace
  (Event, MkEvent, trace_merge_all, trace_shift, trace_shift_merge_all)

theorem open_trace_shift_merge_all
      (p : Type) (k : Nat) (traces : List (List (Event p)))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge_all p traces))
        (trace_merge_all p (map (List (Event p)) (List (Event p)) (trace_shift p k) traces)) =
  trace_shift_merge_all p k traces

const two : Nat = Suc (Suc Zero)
const three : Nat = Suc two

const t0 : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool Zero True) (Nil (Event Bool))
const t1 : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool (Suc Zero) False) (Nil (Event Bool))
const rest_batch : List (List (Event Bool)) =
  Cons (List (Event Bool)) t1 (Nil (List (Event Bool)))
const batch : List (List (Event Bool)) =
  Cons (List (Event Bool)) t0 rest_batch
const empty_batch : List (List (Event Bool)) =
  Nil (List (Event Bool))

const shifted_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool two True)
    (Cons (Event Bool) (MkEvent Bool three False) (Nil (Event Bool)))
const one_sided_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool (Suc Zero) False)
    (Cons (Event Bool) (MkEvent Bool two True) (Nil (Event Bool)))

theorem shifted_batch_merge_value
    : Equal (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool batch))
        shifted_expected =
  Refl

theorem mapped_batch_merge_value
    : Equal (List (Event Bool))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool two) batch))
        shifted_expected =
  Refl

theorem one_sided_merge_value
    : Equal (List (Event Bool))
        (trace_merge_all Bool
          (Cons (List (Event Bool)) (trace_shift Bool two t0) rest_batch))
        one_sided_expected =
  Refl

theorem zero_shift_same
    : Equal (List (Event Bool))
        (trace_shift Bool Zero (trace_merge_all Bool batch))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool Zero) batch)) =
  Refl

theorem closed_batch_law
    : Equal (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool batch))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool two) batch)) =
  trace_shift_merge_all Bool two batch

theorem empty_batch_law_control
    : Equal (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool empty_batch))
        (trace_merge_all Bool
          (map (List (Event Bool)) (List (Event Bool))
            (trace_shift Bool two) empty_batch)) =
  trace_shift_merge_all Bool two empty_batch

theorem wrong_closed_value
    : Equal (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool batch))
        one_sided_expected =
  Refl
```

### `stdlib/time-and-events/trace-shift-merge-all-wrong-closed-value`

- spec: §32, the closed value of the shifted batch merge.
- promise class: durable invariant.
- given: a fresh accepted prefix followed by `wrong_closed_value` alone.
- expect: refuse within this theorem's declaration. Do not pin a
  diagnostic class or message; the same-terminal true value control
  accepts.
- measured: Architect AC-0 reports the wrong-value claim refused by
  `Refl` in scratch; it did not execute this seed fence.
- claimed: shifting and merging this batch yields
  `[(2, True), (3, False)]`, not `[(1, False), (2, True)]`.
- gap: this finite value does not establish the generic law.
- why: the expected list is the actual one-sided merge value; it differs
  from the shifted full-batch result in both event times and order.

## Evidence boundary and provenance

Architect AC-0 reports the open application, closed values, and refusals
from scratch on `4ec0b27f3`. Those observations are not execution of
these seed fences, assembled AC-T, or the official conformance runner.
The seed is an authored expectation only. No test or `ken check` result
is claimed by CV.

Provenance: first-party Ken materials only—the Spec child
`234dde700134cb403f547f5f0edaf947882a167d`, frame
`SPEC-TIME-TRACE-SHIFT-MERGE-ALL`, Architect AC-0
`evt_242vx4nx9w5rk`, existing EventTrace seeds, and first principles.
No external references or copyleft material were consulted.
