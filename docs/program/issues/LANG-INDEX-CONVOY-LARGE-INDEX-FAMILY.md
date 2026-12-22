---
id: LANG-INDEX-CONVOY-LARGE-INDEX-FAMILY
title: "A match over a family whose index type is declared in Type 1 fails with a universe mismatch when an equality over that index is in scope. Find the cause and repair it"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-CONVOY-PLANNER-SIBLING-REFUSALS]
blocks: []
github: null
origin: "Architect evt_3ts85f46fp3tx (thr_1g2fewpcg0veq), successor 2, measured by language-implementer. L1b language: elaborator gaps. No catalog source needs it, so it ranks below the lane's current work. Steward-framed 2026-12-22."
---

# Match on an index that lives in Type 1

## Objective

A single match whose index family is declared in `Type 1`, with an equality
over that index in scope, elaborates. Spec 34 section 3.2: a well-formed
dependent match elaborates.

## Fixed inputs

- Measured by language-implementer at `f2f4c2813`: this program is refused
  with `KernelRejected { TypeMismatch { expected: Type 0, found: Type suc 0 } }`,
  its span covering the whole theorem:

  ```
  data BN : Type 1 where { BZ : BN; BS : BN → BN }
  data BF : BN → Type 1 where { BFZ : (n : BN) → BF (BS n); BFS : (n : BN) → BF n → BF (BS n) }
  theorem t (m : BN) (i : BF m) (y : BF (BS m)) : Equal (BF (BS m)) y y = match y { BFZ _ ↦ Refl; BFS _ j ↦ Refl }
  ```

- Nobody has traced the cause.

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

`crates/ken-elaborator/src/elab.rs` and one test file with its
`scripts/ci-read-sets.d/<test-stem>.tsv` row. No kernel or `catalog/` change.

## Acceptance

- **AC-0 (Architect).** The implementer reports the measured cause and the
  proposed repair. The Architect rules before code.
- **AC-1.** The refused program elaborates and `trusted_base()` is unchanged.
- **AC-2.** The same program with a wrong arm is refused with its span inside
  that arm.
- **AC-3.** Reverting the repair reddens AC-1. CI green.

## Stop

Hand back if the cause is in the kernel, or if a landed row changes.
