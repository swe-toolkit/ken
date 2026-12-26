---
id: RT-INTERP-BOOL-ONE-FORM
title: "A computed Bool and a written one are two values in ken run, so a checked program whose type depends on a comparison stops with an open hole. A primitive that answers a Bool hands over the constructor"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [LANG-PRELUDE-BOOL-OPERATIONS-DERIVED]
blocks: []
github: null
origin: "Architect evt_1b2cq3c0vrr0x on main 448705791; reproduced by the Steward 2026-12-24. Third defect of one cause, after PX11-INTERP-COMPUTED-BOOL-OPERAND and LANG-PRELUDE-BOOL-OPERATIONS-DERIVED."
---

# One value for True, and one for False

## Objective

In `ken run`, a `Bool` that a primitive computed is the same value as a written
one, wherever it is read.

## Fixed inputs

```ken
data T : Bool → Type where { MkT : (b : Bool) → T b }
fn use_true (t : T True) : Int = match t { MkT _ ↦ (7 : Int) }
fn step (n : Int) (m : Int) (b : Bool) : Equal Bool (eq_int n m) b → Int =
  match b { True ↦ λe. use_true (J (λx _. T x) (MkT (eq_int n m)) e); False ↦ λe. (3 : Int) }
fn work (n : Int) (m : Int) : Int = step n m (eq_int n m) Refl
```

- `ken check` accepts it. For equal numbers `ken run` ends with X0002,
  "evaluated to an open hole"; for unequal ones it answers 3.
- Programs: `/workspaces/ken/.scratch/arch-bool/computed.ken`, and the control
  `written.ken`, which sends the comparison through a match and answers 7.
- **Cause:** a primitive answers `EvalVal::Bool`, and a written `True` is a
  constructor node. `values_agree` (`crates/ken-interp/src/eval.rs`) compares
  type indices and calls the two forms different. A unit test beside
  `cast_index` pins that.
- `PX11-INTERP-COMPUTED-BOOL-OPERAND` repaired two host operands for the same
  cause by accepting both forms there.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- **AC-0 (Architect), before code.** The proposed form is the constructor node:
  every primitive that answers a `Bool` hands it over, and the variant
  `EvalVal::Bool` goes, with every reader that accepts both forms. State what it
  costs in a loop that compares at each step, and what the tests that build the
  variant by hand become.

## Acceptance

- **AC-1.** `computed.ken` answers 7 and 3 in `ken run`. The native lane gives
  the same, or its refusal is named.
- **AC-2.** The host operands of PX11 answer as before.
- **AC-3.** A loop of 1,000,000 comparisons takes no more than 10 % longer than
  before; state both times. Mutation: let one primitive answer the wrong
  constructor; a named row reddens. CI is green.

## Stop

- The kernel or the native lane would have to change.

Checks: 4 fired: both programs were checked and run; X0002 against 7. 7 fired:
the direction removes the second form, so all three known readers are covered.
