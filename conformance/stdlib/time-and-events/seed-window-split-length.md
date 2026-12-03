# Adjacent window split preserves event counts — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/69-time-and-events.md` §29.

The public `trace_window_split_length` law uses only the ordered bounds
`lo ≤ mid ≤ hi`; it has no `time_ordered` premise. The unordered trace
below keeps input order `[4,1]` in the whole window, while the appended
subwindows are `[1,4]`. Their counts agree although their lists do not.

Expected behavior is grounded in the Spec child
`105104da53ed9414e1a7455f6f18b5005ea1b3d8` and Architect AC-0
(`evt_5xyv7nq5abmyh`, `evt_1ga4esyfhb38a`). Provenance for this seed:
first-party Ken, the Steward frame, and Architect AC-0 only. No external,
`local/refs`, or copyleft material was consulted.

## Accepted open and unordered clients

The open client applies the law with its two bounds in order and no
trace-order premise. The closed unordered instance uses times 4 then 1
with bounds `[0,2,6]`. Its whole count and sum of subwindow counts are
both two. The separate list values show why the count law is not a list
split law.

```ken
import Core.Classes.LawfulClasses (leq_nat)
import Data.Numeric.Nat.Arithmetic (add)
import Data.Collections.Derived (length, list_append)
import Data.Time.EventTrace
  (Event, MkEvent, trace_window, trace_window_split_length)

theorem split_length_open
      (p : Type) (lo : Nat) (mid : Nat) (hi : Nat) (tr : List (Event p))
    : Equal Bool (leq_nat lo mid) True
      → Equal Bool (leq_nat mid hi) True
      → Equal
        Nat
        (length (Event p) (trace_window p lo hi tr))
        (add
          (length (Event p) (trace_window p lo mid tr))
          (length (Event p) (trace_window p mid hi tr))) =
  trace_window_split_length p lo mid hi tr

const t0 : Nat = Zero
const t1 : Nat = Suc t0
const t2 : Nat = Suc t1
const t3 : Nat = Suc t2
const t4 : Nat = Suc t3
const t5 : Nat = Suc t4
const t6 : Nat = Suc t5

const e4 : Event Bool = MkEvent Bool t4 True
const e1 : Event Bool = MkEvent Bool t1 False
const unordered : List (Event Bool) =
  Cons (Event Bool) e4 (Cons (Event Bool) e1 (Nil (Event Bool)))
const ascending : List (Event Bool) =
  Cons (Event Bool) e1 (Cons (Event Bool) e4 (Nil (Event Bool)))
const only4 : List (Event Bool) = Cons (Event Bool) e4 (Nil (Event Bool))

theorem split_length_unordered_instance :
  Equal
    Nat
    (length (Event Bool) (trace_window Bool t0 t6 unordered))
    (add
      (length (Event Bool) (trace_window Bool t0 t2 unordered))
      (length (Event Bool) (trace_window Bool t2 t6 unordered))) =
  trace_window_split_length Bool t0 t2 t6 unordered Proved Proved

theorem unordered_whole_count :
  Equal Nat (length (Event Bool) (trace_window Bool t0 t6 unordered)) t2 = Proved

theorem unordered_parts_count :
  Equal
    Nat
    (add
      (length (Event Bool) (trace_window Bool t0 t2 unordered))
      (length (Event Bool) (trace_window Bool t2 t6 unordered)))
    t2 = Proved

theorem unordered_window_value :
  Equal
    (List (Event Bool))
    (trace_window Bool t0 t6 unordered)
    unordered = Refl

theorem unordered_append_value :
  Equal
    (List (Event Bool))
    (list_append
      (Event Bool)
      (trace_window Bool t0 t2 unordered)
      (trace_window Bool t2 t6 unordered))
    ascending = Refl
```

### stdlib/time-and-events/window-split-length-open-and-unordered

- spec: §29, `trace_window_split_length`.
- promise class: durable invariant.
- given: an open trace and ordered bounds, then the unordered trace
  `[e4,e1]` with times 4 and 1 under `[0,2,6]`.
- expect: the open client and closed law instance accept; the whole
  count and parts sum each equal two by `Proved`; the whole window is
  `[e4,e1]` and the appended subwindows are `[e1,e4]` by `Refl`.
- measured: law application without a trace-order premise, independent
  closed count proofs, and both concrete list values.
- claimed: the window count is additive across adjacent half-open
  bounds even when trace order is not time order.
- gap: these inputs do not establish the generic law or its proof body.
- why: event 4 lies only in the right window and event 1 only in the
  left; both contribute once to the whole and to the sum.

## Isolated open `Refl` probe

Append only this theorem to a fresh complete copy of the accepted client
above. Its open endpoints are not convertible by computation. Expect the
refusal at this `Refl`; no diagnostic code, message, or span is part of
the claim.

```ken
theorem split_length_open_refl_probe
      (p : Type) (lo : Nat) (mid : Nat) (hi : Nat) (tr : List (Event p))
    : Equal Bool (leq_nat lo mid) True
      → Equal Bool (leq_nat mid hi) True
      → Equal
        Nat
        (length (Event p) (trace_window p lo hi tr))
        (add
          (length (Event p) (trace_window p lo mid tr))
          (length (Event p) (trace_window p mid hi tr))) =
  λlo_mid. λmid_hi. Refl
```

### stdlib/time-and-events/reject-open-split-length-refl

- spec: §29, `trace_window_split_length`.
- promise class: durable invariant.
- given: the accepted open client plus the same law type with a `Refl`
  proof body.
- expect: the accepted prefix passes; the probe refuses at its own
  nonconvertible `Refl` term.
- measured: the right-hand count expression is not definitionally equal
  to the whole count for open `p`, bounds, and trace.
- claimed: a generic application of the checked law is not established
  by bare definitional conversion.
- gap: this failed proof form does not establish that no other proof
  exists; the accepted law application is the counterexample to such a
  broader claim.
- why: the open law client succeeds while this otherwise identical
  declaration supplies no proof of its goal.

## Isolated open `Proved` probe

Append only this theorem to a fresh complete copy of the accepted client
above. Expect `KernelRejected(TypeMismatch)` at this theorem's `Proved`
term. This records the measured open probe; it does not claim that no
other proof exists.

```ken
theorem split_length_open_proved_probe
      (p : Type) (lo : Nat) (mid : Nat) (hi : Nat) (tr : List (Event p))
    : Equal Bool (leq_nat lo mid) True
      → Equal Bool (leq_nat mid hi) True
      → Equal
        Nat
        (length (Event p) (trace_window p lo hi tr))
        (add
          (length (Event p) (trace_window p lo mid tr))
          (length (Event p) (trace_window p mid hi tr))) =
  λlo_mid. λmid_hi. Proved
```

### stdlib/time-and-events/reject-open-split-length-proved

- spec: §29, `trace_window_split_length`.
- promise class: durable invariant.
- given: the accepted open client plus the same law type with a bare
  `Proved` body.
- expect: the accepted prefix passes; the kernel rejects this proof at
  its own `Proved` term with `TypeMismatch`.
- measured: the attempted proof does not discharge the open equality.
- claimed: an unproved open count equation is not accepted as a proof.
- gap: this probe does not rule out other proof terms; the public law
  application above supplies one.
- why: the failed form preserves the law's binders, premises and goal.

## Unordered list-split refusal

Append only this theorem to a fresh complete copy of the accepted client
above. The accepted window and append controls pass first. The false
list equality uses the same unordered trace; expect
`KernelRejected(TypeMismatch)` at its own `Proved` term. This is not a
claim that the ordered-trace list split in §7 is false.

```ken
theorem refuse_unordered_list_split :
  Equal
    (List (Event Bool))
    (trace_window Bool t0 t6 unordered)
    (list_append
      (Event Bool)
      (trace_window Bool t0 t2 unordered)
      (trace_window Bool t2 t6 unordered)) =
  Proved
```

### stdlib/time-and-events/reject-unordered-list-split

- spec: §29 does not assert list equality; §7 states the ordered-trace
  list-split contract.
- promise class: durable invariant.
- given: the accepted unordered trace `[e4,e1]` with bounds `[0,2,6]`.
- expect: the concrete window `[e4,e1]` and appended subwindows
  `[e1,e4]` pass their `Refl` controls; the false equality refuses at
  its own `Proved` term with `TypeMismatch`.
- measured: both lists are computed independently and differ in order.
- claimed: the count law does not make the unordered whole list equal
  to the append of its subwindows.
- gap: this one trace does not state a general law about list results.
- why: `trace_window` retains input order, while the left-then-right
  append places the earlier-time event first.

## Mid-above count controls and refusal

For the bounds `[0,5,3]`, the one event at time 4 is absent from the
whole window but present in the left part; the inverted right part is
empty. The controls establish zero versus one independently. The twin
states the false count equality directly; it does not apply the law
with a false `mid ≤ hi` premise.

Append these accepted controls to a fresh complete copy of the accepted
client above. They use the already declared `only4` event and `[0,5,3]`
bounds; each checks one side of the false equality independently.

```ken
theorem mid_above_whole_count :
  Equal
    Nat
    (length (Event Bool) (trace_window Bool t0 t3 only4))
    t0 = Proved

theorem mid_above_parts_count :
  Equal
    Nat
    (add
      (length (Event Bool) (trace_window Bool t0 t5 only4))
      (length (Event Bool) (trace_window Bool t5 t3 only4)))
    t1 = Proved
```

Append only the following theorem to a fresh complete copy of the
accepted client above, with both count controls appended. Expect
`KernelRejected(TypeMismatch)` at the false equality's own `Proved` term;
both controls must accept first.

```ken
theorem refuse_split_length_mid_above :
  Equal
    Nat
    (length (Event Bool) (trace_window Bool t0 t3 only4))
    (add
      (length (Event Bool) (trace_window Bool t0 t5 only4))
      (length (Event Bool) (trace_window Bool t5 t3 only4))) =
  Proved
```

### stdlib/time-and-events/reject-split-length-mid-above

- spec: §29, `trace_window_split_length` requires `lo ≤ mid ≤ hi`;
  the refusal here is a closed false conclusion, not a failed premise.
- promise class: durable invariant.
- given: event 4 and bounds `[0,5,3]`, with the two accepted count
  controls followed by the false whole-count-equals-parts claim.
- expect: whole count zero and parts sum one both pass by `Proved`; the
  twin refuses at its own `Proved` term with `TypeMismatch`.
- measured: the same trace and bounds yield independently checked
  counts zero and one.
- claimed: the closed equality of those counts is false.
- gap: this single instance does not establish all cases where the
  ordered-bound premises fail.
- why: the controls independently establish zero for the whole and one
  for the parts; the refusal is not a premise or prover-availability
  proxy.

## Evidence boundary

Architect AC-0 checked the public law, helpers, and seed program on
scratch at base `a02979b0c`, including the 18-declaration accepted
client and the measured refusals and value controls. That is design
and oracle evidence, not execution of this authored seed. CV ran no
Ken check, package test, or conformance runner. No official conformance
execution, CI, publication, landing, or landed-trust result is claimed.
