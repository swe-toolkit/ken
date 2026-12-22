---
id: LANG-CONVOY-PLANNER-SIBLING-REFUSALS
title: "Two valid indexed matches are refused by the coherent-frame planner (a top-level match on a compound index, and a premise in a larger universe than the goal), and a missing inner arm under a parameter premise reports an internal error instead of ExhaustivenessError"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-CONVOY-PARAMETER-PREMISE-ARROW-GOAL]
blocks: []
github: null
origin: "Architect ruling evt_4tx7wdkava6te on LANG-CONVOY-PARAMETER-PREMISE-ARROW-GOAL (thr_3nr71ak17af8j), successors 1 to 3; the first was found by language-implementer in evt_28kvf34wmv6w0. L1b language: elaborator gaps. Steward-framed 2026-12-21 as one WP because all three sit in one planner."
---

# Three sibling defects in the coherent-frame planner

## Objective

Two well-formed indexed matches elaborate, and a non-exhaustive one is
reported as such. Spec 34 sections 3.2 and 3.2.1: a well-formed dependent
match elaborates, and a generated term the kernel refuses is an elaborator
defect.

## Fixed inputs

Measured by the Architect at `509c2f7d7` with goal `Nat`, so all three predate
the predecessor. Rows use the `LOGIC`, `FIN`, `FEQ` preamble of
`crates/ken-elaborator/tests/lang_convoy_nested_index_binder_premise.rs`.
Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

1. **Top-level compound index.** Refused with a kernel `TypeMismatch`:

   ```
   fn t (m : Nat) (i : Fin m) (y : Fin (Suc m))
        (p : Holds (feq (Suc m) (FSuc m i) y)) : Nat =
     match y { FZero _ ↦ Zero; FSuc _ j ↦ Zero }
   ```

   Cause: the `!cx.match_frames.is_empty()` guard in `strands_index` and in
   `equation_convoy` (`elab.rs`). Lifting both made this row and its
   `Nat → Nat` twin check and changed none of the Architect's 34 other rows.
   No wider suite was run with the guard lifted.
2. **A premise in a larger universe.** The predecessor's reproducer `s` with an
   added parameter `(g : Holds (feq n x y) → Type)` is refused as
   `Internal("large index convoy constructed an ill-typed index method:
   TypeMismatch { expected: Type 0, found: Type suc 0 }")`. Likely cause,
   **not tested**: the selector is typed at the goal's universe and ignores
   its premises'.
3. **A missing arm.** `s` with one inner arm omitted reports
   `Internal("active premise query contains unknown sentinel ...")`. Without
   `p` the same omission is a proper `ExhaustivenessError`.

## Scope

`crates/ken-elaborator/src/elab.rs` and one test file with its
`scripts/ci-read-sets.d/<test-stem>.tsv` row. No kernel or `catalog/` change.
Amended 2026-12-22 (`evt_7vnxzpc8eg10d`): also
`crates/ken-elaborator/tests/lang_convoy_c1_after_c2_dependency.rs`, where `p5`
becomes an accepting row with two wrong-leaf refusal twins. `p5` is a valid
theorem (Architect `evt_6zym3rtktm1p0`).

## Deliverable

All three repaired on one branch. If one hard-stops, hand off the finished ones
as a cut rather than holding them, except that item 1 must not land without
item 2.

AC-0 to the Architect before code: the measured cause of item 2 and the repair
for items 2 and 3. Item 1's repair is the guard lift above.

## Acceptance

- **AC-1.** Item 1's row, its `Nat → Nat` twin and item 2's row elaborate, with
  `trusted_base()` unchanged. Each is red at the base with the text above.
- **AC-2.** Item 3 reports `ExhaustivenessError` naming the missing
  constructor, with and without the arrow goal.
- **AC-3.** Reverting each repair alone reddens its own row; name the row and
  assertion. For items 1 and 2, a wrong arm in the same program is refused with
  its span inside that arm (`refused_in_arm`, from the predecessor).
- **AC-4.** The existing `LANG-CONVOY-*` and `LANG-INDEX-CONVOY-*` test
  binaries stay green on the exact tip, and CI is green.

## Stop

Hand back if a repair needs a kernel change, if lifting the guard changes the
result of a landed row other than `p5`, or if a source the base refused with a
user error becomes accepted.

Checks: 4 fired: the three programs are the Architect's measured rows; the
Steward did not run them. 7 fired: this WP is the sibling sweep of the
predecessor's fix. 8 fired: a kernel refusal is what the defect itself
produces, so AC-3 discriminates by span.
