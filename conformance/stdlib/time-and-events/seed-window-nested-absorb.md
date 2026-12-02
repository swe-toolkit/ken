# A nested window is absorbed by the wider window — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/69-time-and-events.md` §28.

The accepted client applies the public law with both nesting premises in
its open generic form. Its closed instance uses `[3,6)` inside `[1,9)`
on events at 1, 4, and 7. Independent `Refl` controls compute each side
of that nested equality and each side of the non-nested twin. The twin
changes only the claim: `[1,6)` is not inside `[3,9)`, which drops the
time-1 event from the outer result.

## Accepted client

```ken
import Core.Classes.LawfulClasses (leq_nat)
import Data.Time.EventTrace
  (Event, MkEvent, trace_window, trace_window_nested_absorb)

theorem nested_absorb_open
      (p : Type) (lo1 : Nat) (hi1 : Nat) (lo2 : Nat) (hi2 : Nat)
      (tr : List (Event p))
    : Equal Bool (leq_nat lo2 lo1) True
      → Equal Bool (leq_nat hi1 hi2) True
      → Equal
        (List (Event p))
        (trace_window p lo2 hi2 (trace_window p lo1 hi1 tr))
        (trace_window p lo1 hi1 tr) =
  trace_window_nested_absorb p lo1 hi1 lo2 hi2 tr

const t0 : Nat = Zero
const t1 : Nat = Suc t0
const t2 : Nat = Suc t1
const t3 : Nat = Suc t2
const t4 : Nat = Suc t3
const t5 : Nat = Suc t4
const t6 : Nat = Suc t5
const t7 : Nat = Suc t6
const t8 : Nat = Suc t7
const t9 : Nat = Suc t8

const e1 : Event Bool = MkEvent Bool t1 True
const e4 : Event Bool = MkEvent Bool t4 False
const e7 : Event Bool = MkEvent Bool t7 True
const tr : List (Event Bool) =
  Cons (Event Bool) e1
    (Cons (Event Bool) e4
      (Cons (Event Bool) e7 (Nil (Event Bool))))
const only4 : List (Event Bool) =
  Cons (Event Bool) e4 (Nil (Event Bool))
const inner_value : List (Event Bool) =
  Cons (Event Bool) e1
    (Cons (Event Bool) e4 (Nil (Event Bool)))

theorem nested_absorb_closed_instance :
  Equal (List (Event Bool))
    (trace_window Bool t1 t9 (trace_window Bool t3 t6 tr))
    (trace_window Bool t3 t6 tr) =
  trace_window_nested_absorb Bool t3 t6 t1 t9 tr Proved Proved

theorem nested_inner_value :
  Equal (List (Event Bool)) (trace_window Bool t3 t6 tr) only4 = Refl

theorem nested_outer_after_inner_value :
  Equal (List (Event Bool))
    (trace_window Bool t1 t9 (trace_window Bool t3 t6 tr))
    only4 = Refl

theorem twin_inner_value :
  Equal (List (Event Bool)) (trace_window Bool t1 t6 tr) inner_value = Refl

theorem twin_outer_after_inner_value :
  Equal (List (Event Bool))
    (trace_window Bool t3 t9 (trace_window Bool t1 t6 tr))
    only4 = Refl
```

### stdlib/time-and-events/nested-window-absorption

- spec: `spec/50-stdlib/69-time-and-events.md` §28.
- promise class: durable invariant.
- given: the open generic client, the closed nested instance, and four
  independent exact-value controls above.
- expect: the open client accepts by direct application of the public
  law; the closed instance accepts with `Proved Proved`; all four
  closed controls accept by `Refl`.
- measured: the generic type has both stated bound premises; the law is
  applied at the exact binder order. The right and left sides of the
  closed nested instance both reduce independently to `only4`. The twin
  controls independently reduce to `inner_value` and `only4`.
- claimed: for every payload type and trace, applying the wider outer
  window after the inner window returns the inner window's trace when
  `lo2 ≤ lo1` and `hi1 ≤ hi2`.
- gap: a generic application and finite closed controls do not
  independently establish the public theorem's proof body.
- why: the open client exercises the reusable law under both premises;
  the separate values prevent the law application from serving as its
  own result oracle.

## Refused non-nested absorption

The input below is a fresh copy of the entire accepted client above,
with only the false claim appended. The accepted prefix must pass before
the appended theorem is checked.

```ken
import Core.Classes.LawfulClasses (leq_nat)
import Data.Time.EventTrace
  (Event, MkEvent, trace_window, trace_window_nested_absorb)

theorem nested_absorb_open
      (p : Type) (lo1 : Nat) (hi1 : Nat) (lo2 : Nat) (hi2 : Nat)
      (tr : List (Event p))
    : Equal Bool (leq_nat lo2 lo1) True
      → Equal Bool (leq_nat hi1 hi2) True
      → Equal
        (List (Event p))
        (trace_window p lo2 hi2 (trace_window p lo1 hi1 tr))
        (trace_window p lo1 hi1 tr) =
  trace_window_nested_absorb p lo1 hi1 lo2 hi2 tr

const t0 : Nat = Zero
const t1 : Nat = Suc t0
const t2 : Nat = Suc t1
const t3 : Nat = Suc t2
const t4 : Nat = Suc t3
const t5 : Nat = Suc t4
const t6 : Nat = Suc t5
const t7 : Nat = Suc t6
const t8 : Nat = Suc t7
const t9 : Nat = Suc t8

const e1 : Event Bool = MkEvent Bool t1 True
const e4 : Event Bool = MkEvent Bool t4 False
const e7 : Event Bool = MkEvent Bool t7 True
const tr : List (Event Bool) =
  Cons (Event Bool) e1
    (Cons (Event Bool) e4
      (Cons (Event Bool) e7 (Nil (Event Bool))))
const only4 : List (Event Bool) =
  Cons (Event Bool) e4 (Nil (Event Bool))
const inner_value : List (Event Bool) =
  Cons (Event Bool) e1
    (Cons (Event Bool) e4 (Nil (Event Bool)))

theorem nested_absorb_closed_instance :
  Equal (List (Event Bool))
    (trace_window Bool t1 t9 (trace_window Bool t3 t6 tr))
    (trace_window Bool t3 t6 tr) =
  trace_window_nested_absorb Bool t3 t6 t1 t9 tr Proved Proved

theorem nested_inner_value :
  Equal (List (Event Bool)) (trace_window Bool t3 t6 tr) only4 = Refl

theorem nested_outer_after_inner_value :
  Equal (List (Event Bool))
    (trace_window Bool t1 t9 (trace_window Bool t3 t6 tr))
    only4 = Refl

theorem twin_inner_value :
  Equal (List (Event Bool)) (trace_window Bool t1 t6 tr) inner_value = Refl

theorem twin_outer_after_inner_value :
  Equal (List (Event Bool))
    (trace_window Bool t3 t9 (trace_window Bool t1 t6 tr))
    only4 = Refl

-- Refuse: [1,6) is not inside [3,9); the outer window drops e1.
theorem refuse_absorb_non_nested :
  Equal (List (Event Bool))
    (trace_window Bool t3 t9 (trace_window Bool t1 t6 tr))
    (trace_window Bool t1 t6 tr) = Refl
```

### stdlib/time-and-events/reject-non-nested-absorption

- spec: `spec/50-stdlib/69-time-and-events.md` §28.
- promise class: durable invariant.
- given: a fresh copy of the complete accepted client, followed only
  by `refuse_absorb_non_nested`.
- expect: the accepted prefix passes; the appended equality is refused
  at its own `Refl`.
- measured: the accepted prefix establishes the inner result as
  `[e1,e4]` and the nested outer result as `[e4]`; the appended claim
  equates those different lists.
- claimed: absorption does not hold for this non-nested pair without
  the bound premises.
- gap: this counterexample does not characterize every pair that fails
  either nesting premise.
- why: the same accepted prefix has true closed `Refl` controls for
  each side of the nested instance and each side of the twin trace. The
  refusal is therefore tied to the event at time 1, not to an earlier
  input or an unexercised proof form.

## Evidence boundary

Architect AC-0 reports that its isolated proposed-law scratch check
found the open equality does not close by computation, while the closed
nested values and the non-nested twin have the outcomes recorded above.
Those scratch observations are not execution of this committed seed or
of the official conformance runner. This file records authored inputs
and expected behavior only; no official seed execution, CI, publication,
or landing is claimed. The vacuous same-form case and premise-refusal
variants are not seed rows.
