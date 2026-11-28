# Sorting a trace twice is sorting it once

Format: `../../README.md`.
Spec: `spec/50-stdlib/69-time-and-events.md` §25.
Architect AC-0: `evt_2m246jydt40g0`.
Base: `46c1a6471836676caf863128cb15df64373ca402`.

The idempotence law has no ordering premise. The fixed-point law does:
sorting a time-ordered trace returns that same trace. The open clients
keep the trace variable generic; the closed `[3, 1]` fixture shows why
sorting an arbitrary trace need not be the identity.

## Accepted clients

Use this complete prefix for the accepted rows and as the starting point
for each isolated refusal.

```ken
import Data.Collections.Derived (sort)
import Data.Time.EventTrace
  (Event, MkEvent, event_before, time_ordered, trace_sort_idempotent,
    trace_ordered_sort_fixed)

theorem sorted_twice_open (tr : List (Event Bool))
    : Equal
        (List (Event Bool))
        (sort (Event Bool) (event_before Bool) (sort (Event Bool) (event_before Bool) tr))
        (sort (Event Bool) (event_before Bool) tr) =
  trace_sort_idempotent Bool tr

theorem ordered_fixed_open (tr : List (Event Bool))
    (ordered : time_ordered Bool tr)
    : Equal (List (Event Bool))
        (sort (Event Bool) (event_before Bool) tr) tr =
  trace_ordered_sort_fixed Bool tr ordered

const one : Nat = Suc Zero
const three : Nat = Suc (Suc (Suc Zero))
const e3 : Event Bool = MkEvent Bool three True
const e1 : Event Bool = MkEvent Bool one False
const unsorted : List (Event Bool) =
  Cons (Event Bool) e3 (Cons (Event Bool) e1 (Nil (Event Bool)))
const ascending : List (Event Bool) =
  Cons (Event Bool) e1 (Cons (Event Bool) e3 (Nil (Event Bool)))

theorem closed_sort_reorders
    : Equal (List (Event Bool))
        (sort (Event Bool) (event_before Bool) unsorted) ascending =
  Refl

theorem closed_by_law
    : Equal
        (List (Event Bool))
        (sort (Event Bool) (event_before Bool)
          (sort (Event Bool) (event_before Bool) unsorted))
        (sort (Event Bool) (event_before Bool) unsorted) =
  trace_sort_idempotent Bool unsorted
```

### stdlib/time-and-events/trace-sort-idempotent-open

- spec: §25, `trace_sort_idempotent`.
- promise class: durable invariant.
- given: an arbitrary open trace `tr`.
- expect: `sorted_twice_open` accepts by applying the public law.
- measured: Architect D0 checked this open client in scratch.
- claimed: sorting twice equals sorting once for every trace.
- gap: the client applies the law; it does not check its generic proof body.
- controls: D0's `Refl` alternative failed with
  `ElabError::TypeMismatch` at the body span; `Proved` failed with
  `KernelRejected(TypeMismatch)` inside the claim span.
- why: an open trace does not reduce to a list on which sorting computes.

### stdlib/time-and-events/trace-ordered-sort-fixed-open

- spec: §25, `trace_ordered_sort_fixed`.
- promise class: durable invariant.
- given: an arbitrary open trace and its `time_ordered` proof.
- expect: `ordered_fixed_open` accepts by applying the public law.
- measured: Architect D0 checked this open client in scratch.
- claimed: sorting a time-ordered trace returns that trace.
- gap: this client applies the law; it does not check its generic proof body.
- controls: D0's `Refl` alternative failed with
  `ElabError::TypeMismatch` at the body span; `Proved` failed with
  `KernelRejected(TypeMismatch)` inside the claim span.
- why: the ordering premise is what makes the fixed-point claim hold.

### stdlib/time-and-events/trace-sort-closed-reorders

- spec: §25, sorting the closed trace `[3, 1]`.
- promise class: durable invariant.
- given: `unsorted = [e3, e1]` and `ascending = [e1, e3]`.
- expect: `closed_sort_reorders` accepts by `Refl`; in a fresh copy of
  the prefix, changing only its RHS from `ascending` to `unsorted` rejects.
- measured: Architect D0 observed the ascending control accept and the
  changed-RHS claim reject.
- claimed: sorting this trace produces `[1, 3]`, not `[3, 1]`.
- gap: the closed fixture is not a generic sorting law.
- why: the two timestamps are strictly out of order, so the sorted list
  differs from the input.

In a fresh copy of the accepted prefix, replace only the right endpoint
of `closed_sort_reorders` with `unsorted`; this same-form false claim
must reject:

```ken
theorem closed_sort_reorders
    : Equal (List (Event Bool))
        (sort (Event Bool) (event_before Bool) unsorted) unsorted =
  Refl
```

### stdlib/time-and-events/trace-sort-idempotent-closed-usage

- spec: §25, `trace_sort_idempotent`.
- promise class: durable invariant.
- given: the closed trace `[3, 1]`.
- expect: `closed_by_law` accepts by applying the public law.
- measured: Architect D0 observed this client accepted by the law and by
  `Refl` alone.
- claimed: the law can be used on a closed trace.
- gap: this row is usage-only; closed computation also proves it.
- why: both sides reduce to the same sorted list `[1, 3]`.

## Isolated refused claim

Start from a fresh complete copy of the accepted prefix and append only
the theorem below. The law-closing refusal is not a substitute for the
closed `[3, 1]` counterexample, which shows that sorting is not the
identity on arbitrary traces.

```ken
theorem sort_is_identity (tr : List (Event Bool))
    : Equal (List (Event Bool))
        (sort (Event Bool) (event_before Bool) tr) tr =
  trace_sort_idempotent Bool tr
```

### stdlib/time-and-events/reject-sort-without-order

- spec: §25, `trace_ordered_sort_fixed` requires an ordering premise.
- promise class: durable invariant.
- given: a fresh accepted prefix with open `tr` and no `time_ordered`
  premise on the claim.
- expect: `sort_is_identity` refuses with
  `KernelRejected(TypeMismatch)` inside its claim.
- measured: Architect D0 observed the law-closing twin refuse; the
  `Proved` and fixed-point-law closings also refused with
  `KernelRejected(TypeMismatch)`, while `Refl` gave
  `ElabError::TypeMismatch`.
- claimed: sorting every trace leaves the original trace unchanged.
- gap: the refusal does not by itself prove this claim false.
- controls: the closed `[3, 1]` sorting control establishes a concrete
  non-fixed input.
- why: idempotence relates two sorts to one sort; it does not remove the
  remaining sort for an unordered trace.

## Evidence boundary

Architect AC-0 (`evt_2m246jydt40g0`) checked both laws and their open
clients in scratch on base
`46c1a6471836676caf863128cb15df64373ca402`, with unchanged exact
trusted `GlobalId` sets. D0 measured each open law client accepted by its
law, while `Refl` refused with `ElabError::TypeMismatch` at the body
span and `Proved` with `KernelRejected(TypeMismatch)` inside the claim
span. For the no-order identity twin,
D0 measured the law, `Proved`, and fixed-point-law closings refuse with
`KernelRejected(TypeMismatch)` and `Refl` refuse with
`ElabError::TypeMismatch`. It also measured sorting `[3, 1]` to
`[1, 3]` and refusal after changing only the result to `[3, 1]`.

The preceding D0 measurements are scratch evidence, not execution of this
authored Markdown seed. On exact candidate
`1340e93bd29d5923c4bf62ded7457a7d01c3d809`, the candidate-local AC-T
target `cat_time_sort_idempotent` passed 5/5 (exit 0; 0 failed).
The test includes this seed via `include_str!`, extracts and parses
its Ken fences, and elaborates the accepted prefix, isolated refusal,
and controlled variants. Its exact trusted `GlobalId` set equality
assertion passed. This is candidate-local package-test evidence,
not official conformance-runner execution. CV ran no tests. The seed has
not been executed by the official conformance runner. No CI, publication,
or landing is claimed.

Clean-room provenance: no `local/refs/` or external reference
implementations were consulted. This seed is grounded in the approved
Spec child, Architect AC-0, and first principles.
