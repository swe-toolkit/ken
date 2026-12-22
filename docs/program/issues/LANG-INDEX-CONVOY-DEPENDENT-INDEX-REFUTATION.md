---
id: LANG-INDEX-CONVOY-DEPENDENT-INDEX-REFUTATION
title: "A constructor whose index cannot match is still demanded as a match arm when a later index's type depends on an earlier one. Let the omitted-arm check refute it, as spec 34 section 4.3 allows"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-CONVOY-PLANNER-SIBLING-REFUSALS]
blocks: []
github: null
origin: "Architect evt_3ts85f46fp3tx (thr_1g2fewpcg0veq), successor 1. L1b language: elaborator gaps. No catalog source needs it, so it ranks below the lane's current work. Steward-framed 2026-12-22."
---

# Refute a constructor by its dependent index

## Objective

This program elaborates. `PS` cannot have the index `FZero Zero`, so spec 34
section 4.3 lets the arm be omitted:

```
data Fin : Nat → Type where { FZero : (n : Nat) → Fin (Suc n); FSuc : (n : Nat) → Fin n → Fin (Suc n) }
data P : (n : Nat) → Fin n → Type where { PZ : (n : Nat) → P (Suc n) (FZero n); PS : (n : Nat) → (i : Fin n) → P (Suc n) (FSuc n i) }
fn e (x : P (Suc Zero) (FZero Zero)) : Nat = match x { PZ _ ↦ Zero }
```

## Fixed inputs

- Measured by the Architect: refused for a missing `PS`. Writing the arm
  works, so the defect is incomplete, not unsound.
- Cause, by the Architect's reading: `method_index_premise_pairs` generates
  no equation for an index whose type mentions an earlier index, so nothing
  can refute the constructor.

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

`crates/ken-elaborator/src/elab.rs` and one test file with its
`scripts/ci-read-sets.d/<test-stem>.tsv` row. No kernel or `catalog/` change.

## Acceptance

- **AC-0 (Architect).** Rules how to state an equation between two terms
  whose types differ. No code before the ruling.
- **AC-1.** The program above elaborates and `trusted_base()` is unchanged.
- **AC-2.** The same match at a scrutinee of type `P (Suc n) i`, with `i` a
  variable, is still refused with `ExhaustivenessError` naming `PS`.
- **AC-3.** Reverting the repair reddens AC-1 only. CI green.

## Stop

Hand back if the repair needs a kernel change, or if a landed row changes.
