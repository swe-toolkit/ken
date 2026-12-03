# Shifting a trace shifts its windows

Format: `../../README.md`.
Spec: `spec/50-stdlib/69-time-and-events.md` §30.
Architect AC-0: `evt_rt6y55c6cfpb`.

Status: authored expectation; not executed by CV. The seed targets §30's
public API, which is specified in the separate Spec child and absent from
this assigned base. It does not verify the generic proof body. CV ran no
`ken check`, tests, or official conformance runner; no CI, publication, or
landing is claimed.

## Accepted client and controls

This extends AC-0 §4's accepted client with direct cases for the
additional §30 contracts. The open `trace_window_shift` application
keeps all five inputs open. Closed controls cover one-event windows,
`event_shift` payload, `trace_shift` order and multiplicity, and both
Nat Order cancellation laws.

```ken
import Core.Classes.LawfulClasses (leq_nat)

import Data.Numeric.Nat.Arithmetic (add)

import Data.Numeric.Nat.Order (leq_nat_add_right_equiv, lt_nat)

import Data.Time.EventTrace (Event, MkEvent, trace_window, event_shift, trace_shift, trace_window_shift)

theorem window_shift
      (p : Type) (k : Nat) (lo : Nat) (hi : Nat) (tr : List (Event p))
    : Equal
        (List (Event p))
        (trace_window p (add lo k) (add hi k) (trace_shift p k tr))
        (trace_shift p k (trace_window p lo hi tr)) =
  trace_window_shift p k lo hi tr

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two

const early : List (Event Bool) = Cons (Event Bool) (MkEvent Bool one True) (Nil (Event Bool))

theorem shifted_bounds_keep
    : Equal
        (List (Event Bool))
        (trace_window Bool (add Zero two) (add two two) (trace_shift Bool two early))
        (Cons (Event Bool) (MkEvent Bool three True) (Nil (Event Bool))) =
  Refl

theorem unshifted_bounds_empty
    : Equal (List (Event Bool)) (trace_window Bool Zero two (trace_shift Bool two early)) (Nil (Event Bool)) =
  Proved

theorem shifted_window_of_early
    : Equal
        (List (Event Bool))
        (trace_shift Bool two (trace_window Bool Zero two early))
        (Cons (Event Bool) (MkEvent Bool three True) (Nil (Event Bool))) =
  Refl

theorem zero_shift_unshifted_bounds
    : Equal
        (List (Event Bool))
        (trace_window Bool Zero two (trace_shift Bool Zero early))
        (trace_shift Bool Zero (trace_window Bool Zero two early)) =
  Refl

const four : Nat = Suc three
const five : Nat = Suc (Suc three)
const seven : Nat = Suc (Suc five)

const late_event : Event Bool = MkEvent Bool five True
const early_false_event : Event Bool = MkEvent Bool one False
const early_true_event : Event Bool = MkEvent Bool one True
const middle_event : Event Bool = MkEvent Bool four False

const trace_order_probe : List (Event Bool) =
  Cons (Event Bool) late_event
    (Cons (Event Bool) early_false_event
      (Cons (Event Bool) early_true_event
        (Cons (Event Bool) middle_event (Nil (Event Bool)))))

const trace_order_shifted : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool seven True)
    (Cons (Event Bool) (MkEvent Bool three False)
      (Cons (Event Bool) (MkEvent Bool three True)
        (Cons (Event Bool) (MkEvent Bool (Suc five) False) (Nil (Event Bool)))))

theorem event_shift_time_and_payload
    : Equal
        (Event Bool)
        (event_shift Bool two (MkEvent Bool one True))
        (MkEvent Bool three True) =
  Refl

theorem trace_shift_order_payload_and_no_sort
    : Equal
        (List (Event Bool))
        (trace_shift Bool two trace_order_probe)
        trace_order_shifted =
  Refl

const duplicate_event : Event Bool = MkEvent Bool one True
const duplicate_trace : List (Event Bool) =
  Cons (Event Bool) duplicate_event
    (Cons (Event Bool) duplicate_event (Nil (Event Bool)))
const shifted_duplicate_trace : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool three True)
    (Cons (Event Bool) (MkEvent Bool three True) (Nil (Event Bool)))

theorem trace_shift_duplicate_multiplicity
    : Equal
        (List (Event Bool))
        (trace_shift Bool two duplicate_trace)
        shifted_duplicate_trace =
  Refl

theorem leq_add_right_equiv_open
      (a : Nat) (b : Nat) (c : Nat)
    : Equal Bool
        (leq_nat (add a c) (add b c))
        (leq_nat a b) =
  leq_nat_add_right_equiv a b c

theorem lt_add_cancel_right_open
      (a : Nat) (b : Nat) (c : Nat)
    : Equal Bool
        (lt_nat (add a c) (add b c))
        (lt_nat a b) =
  (proof add_cancel_r for lt_nat) a b c

theorem leq_add_right_true_closed
    : Equal Bool
        (leq_nat (add one two) (add two two))
        (leq_nat one two) =
  Proved

theorem leq_add_right_false_closed
    : Equal Bool
        (leq_nat (add two two) (add one two))
        (leq_nat two one) =
  Proved

theorem lt_add_cancel_right_true_closed
    : Equal Bool
        (lt_nat (add one two) (add two two))
        (lt_nat one two) =
  Proved

theorem lt_add_cancel_right_false_closed
    : Equal Bool
        (lt_nat (add two two) (add one two))
        (lt_nat two one) =
  Proved
```

### stdlib/time-and-events/trace-window-shift-open-law

- spec: `spec/50-stdlib/69-time-and-events.md` §30,
  `trace_window_shift`.
- promise class: durable invariant.
- given: the complete accepted prefix above, with `p`, `k`, `lo`,
  `hi`, and `tr` open in `window_shift`.
- expect: the prefix is accepted, including the open law application.
- measured: AC-0's scratch check accepted its original `window_shift`
  client; it did not run this extended seed or the official runner.
- claimed: clients can apply the public law without an ordering or
  nonzero-shift premise.
- gap: this client does not verify the generic law's proof body.
- controls: the closed rows below exercise the shifted bounds, the
  unshifted bounds, and zero shift on one trace.
- why: the open application demonstrates use of the public law rather
  than an equality that closes only by computation.

### stdlib/time-and-events/trace-window-shift-closed-controls

- spec: `spec/50-stdlib/69-time-and-events.md` §30.
- promise class: durable invariant.
- given: `early` is the singleton event at time 1; `two` is the shift.
- expect: the prefix is accepted. `shifted_bounds_keep` and
  `shifted_window_of_early` both produce the event at time 3;
  `unshifted_bounds_empty` produces the empty list; and
  `zero_shift_unshifted_bounds` accepts.
- measured: AC-0's scratch client checked the original four window
  controls; it did not run the added `trace_shift` or Nat Order cases.
- claimed: on this trace, the shifted interval `[2, 4)` keeps the
  shifted event, while the unchanged interval `[0, 2)` does not; a zero
  shift leaves the window result unchanged.
- gap: one event and two shift values do not establish the universal
  law or characterize other traces.
- controls: the shifted and unshifted windows are contrasted at `k = 2`;
  `k = 0` shows that the unshifted-bounds claim is sometimes true.
- why: the event moves from time 1 to time 3, across the upper bound 2.

### stdlib/time-and-events/event-shift-time-and-payload

- spec: `spec/50-stdlib/69-time-and-events.md` §30, `event_shift`.
- promise class: durable invariant.
- given: one `MkEvent Bool one True`, shifted by `two`.
- expect: `event_shift_time_and_payload` accepts and yields the event
  at time 3 with payload `True`.
- intended observation: a direct closed `Equal (Event Bool)` comparison
  of the `event_shift` result, checked by `Refl`.
- claimed: this event's time increases by two and its payload is kept.
- gap: one payload and time do not establish the function for every
  event or payload type.
- why: the comparison observes both the changed timestamp and preserved
  payload.

### stdlib/time-and-events/trace-shift-order-payload-no-sort

- spec: `spec/50-stdlib/69-time-and-events.md` §30, `trace_shift`.
- promise class: durable invariant.
- given: `trace_order_probe` has times `[5, 1, 1, 4]` and payloads
  `[True, False, True, False]`; shift `two`.
- expect: `trace_shift_order_payload_and_no_sort` accepts with output
  times `[7, 3, 3, 6]` and payloads `[True, False, True, False]`.
- intended observation: a direct closed list comparison of
  `trace_shift` with the exact shifted event sequence, checked by `Refl`.
- claimed: this output preserves input order, payloads, and the order of
  distinct-payload events tied at time 1; it does not sort by time.
- gap: one trace does not establish preservation for all lists.
- why: ascending or descending time sorting changes the non-monotone
  output order; the tied payloads expose a change in their relative order.

### stdlib/time-and-events/trace-shift-duplicate-multiplicity

- spec: `spec/50-stdlib/69-time-and-events.md` §30, `trace_shift`.
- promise class: durable invariant.
- given: `duplicate_trace` contains two identical events at time 1;
  shift `two`.
- expect: `trace_shift_duplicate_multiplicity` accepts with two
  identical events at time 3.
- intended observation: an exact output-list comparison retains two
  occurrences.
- claimed: `trace_shift` preserves event multiplicity.
- gap: a single duplicate pair does not establish multiplicity for all
  traces.
- why: deduplicating the input changes the expected output from two
  occurrences to one.

### stdlib/time-and-events/nat-order-leq-add-right-equiv

- spec: `spec/50-stdlib/69-time-and-events.md` §30,
  `leq_nat_add_right_equiv`.
- promise class: durable invariant.
- given: the open `a`, `b`, `c` client plus closed increasing and
  decreasing pairs with shared right summand `two`.
- expect: `leq_add_right_equiv_open` applies the public law, and the
  closed `True` and `False` comparison equalities accept.
- intended observation: the public theorem application has all three
  inputs open; the closed controls compute both Boolean outcomes.
- claimed: adding the same right summand preserves the non-strict
  Boolean comparison.
- gap: the closed pairs do not prove the universal law; the open client
  relies on the checked public theorem.
- why: both truth values are observed with the same nonzero summand.

### stdlib/time-and-events/nat-order-lt-add-cancel-r

- spec: `spec/50-stdlib/69-time-and-events.md` §30,
  `lt_nat::add_cancel_r`.
- promise class: durable invariant.
- given: the open `a`, `b`, `c` client plus closed increasing and
  decreasing pairs with shared right summand `two`.
- expect: `lt_add_cancel_right_open` applies the public attached proof,
  and the closed `True` and `False` comparison equalities accept.
- intended observation: the attached proof application has all three
  inputs open; the closed controls compute both Boolean outcomes.
- claimed: adding the same right summand preserves the strict Boolean
  comparison.
- gap: the closed pairs do not prove the universal law; the open client
  relies on the checked public proof.
- why: both truth values are observed with the same nonzero summand.

## Refuse the same-form unshifted-bounds twin

Use a fresh copy of the complete accepted prefix above and append only
the twin below. It applies the same public law but leaves the shifted
trace's window bounds unchanged.

```ken
theorem window_shift_unshifted_bounds
      (p : Type) (k : Nat) (lo : Nat) (hi : Nat) (tr : List (Event p))
    : Equal
        (List (Event p))
        (trace_window p lo hi (trace_shift p k tr))
        (trace_shift p k (trace_window p lo hi tr)) =
  trace_window_shift p k lo hi tr
```

### stdlib/time-and-events/reject-trace-window-shift-unshifted-bounds

- spec: `spec/50-stdlib/69-time-and-events.md` §30,
  `trace_window_shift`.
- promise class: durable invariant.
- given: a fresh accepted prefix, followed by the twin alone.
- expect: `window_shift_unshifted_bounds` is refused with
  `KernelRejected(TypeMismatch)` within its declaration. Do not pin a
  span or diagnostic message.
- measured: AC-0 reported this refusal for its original accepted
  prefix; the extended prefix and its appended twin have not been run.
- claimed: shifting a trace without shifting the window bounds does not
  preserve the window for all inputs.
- gap: one counterexample does not characterize every trace or bound.
- controls: at `k = 2`, `unshifted_bounds_empty` is empty while
  `shifted_window_of_early` is the time-3 event. At `k = 0`,
  `zero_shift_unshifted_bounds` shows the same unshifted-bounds claim
  can hold.
- why: the law's left-hand window uses both shifted bounds; the twin
  omits that shift and fails on the closed `k = 2` control.

## Evidence boundary and provenance

AC-0 also observed that bare open `Refl` and `Proved` did not close the
true law goal. A closed false twin at `k = 2` was refused under its
scratch `Refl` and `Proved` probes. These are proof-form observations,
not promises in this seed; only the same-form law-application twin above
is the refusal case. Nonempty list equalities use `Refl` in the accepted
controls; empty-list and closed Boolean equalities use `Proved`.

The added `event_shift` and `trace_shift` cases are authored from §30;
the closed Nat comparisons are derived from assigned-base `add`,
`leq_nat`, and `lt_nat`. AC-0 did not run these seed clients. The extended
accepted prefix and its appended twin have not been executed, and this child
establishes no local or official conformance run.

Provenance: first-party Ken materials only—Architect AC-0
`evt_rt6y55c6cfpb`, the Spec §30 child
`b372ffe141eb6bb64a5ddf27e98d0ad63b6cc913` (context only; not included),
assigned-base Nat arithmetic/order definitions for the closed comparison
controls, and the assigned-base conformance README and seed format. No
external references, `local/refs`, or copyleft material were consulted.
