---
id: LANG-NESTED-ARM-OUTER-NAME-AFTER-INNER-SPLIT
title: "A regression on main: inside a nested match, naming the outer scrutinee after the inner match has refined its index is refused with K0004. Keep the outer name's value and type in agreement"
status: active
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NESTED-ARM-SCRUTINEE-NAME]
blocks: []
github: null
origin: "Adversary evt_5634fryxfvbxq finding 1, on SERIAL-BATCH-LANG-REFUSALS f74951cbf. Reproduced by the Steward on compilers from before and after it. Steward-framed 2026-12-23."
---

# The outer scrutinee's name survives an inner split

## Objective

Inside `match v { VCons b h r ↦ match u { ... } }`, the name `v` and the term
`VCons b h r` are interchangeable in every inner arm (spec 34 §3.3).

## Fixed inputs

```ken
fn t (m : Nat) (u : Vec Nat m) (v : Vec Nat (Suc m)) : Nat =
  match v { VCons b h r ↦ match u { VNil ↦ len (Suc m) v; VCons c i s ↦ Zero } }
```

- **Before `f74951cbf`** this checks and the form with `VCons Nat b h r`
  written out is refused. **At `bda82a246`** it is the other way round.
- **These check on the new compiler:** `let w : Vec Nat (Suc m) = v` before the
  inner match; `u` matched first.
- **Cause, reported and not repeated:** `install_arm_coordinates` in `elab.rs`
  no longer returns early for a frame with no `scrutinee_level`. Restoring that
  return trades one refusal for the other, so it is not the repair.
- **Mechanism, by reading only:** the outer coordinate's stored value is
  rewritten through the inner arm's renaming while its field keeps its old
  type.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0 is ruled (`evt_1rr9jsm7vdcy7`; reference commit `dbd622e7b`, `elab.rs`
only). The outer name keeps its spelled-out constructor. The inner split
rewrites its stored value and its stored type by the same moves, and the
carried binders are ordered by dependency. The second part also accepts a
premise on the outer scrutinee, `p3` in the ruling.

## Acceptance

- **AC-1.** These check: the program above; the use in the `VCons c i s` arm;
  `len (Suc b) v`; `u : Fin m`; `x : Fin (Suc m)` used under `FSuc a j` with an
  inner match on `u : Fin m`; the written-out form.
- **AC-2.** The ruling's accepted and refused rows are in the test. The rows of
  `lang_nested_arm_scrutinee_name` and `lang_convoy_planner_sibling_refusals`
  stay green, and a use that is ill-typed in the arm is still refused.
- **AC-3.** Four mutants, each red on a named row: each of the two changes
  undone, the early return restored, and the type left untouched.

## Stop

The repair needs a kernel change or a new conversion rule.

Checks: 7 fired: the counterexample and its written-out twin were both run.
