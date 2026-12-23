---
id: LANG-CONVOY-PLANNER-SIBLING-REFUSALS
title: "Two valid indexed matches are refused by the coherent-frame planner (a top-level match on a compound index, and a premise in a larger universe than the goal), and a missing inner arm under a parameter premise reports an internal error instead of ExhaustivenessError"
status: merged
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
Amended again 2026-12-22 on the Architect's ruling `evt_733r1djb8kb8c`, after
CI on `10b1b21a9`: also `record_index_sigma_closure.rs` (one extra arm; its
assertion stays) and `crates/ken-cli/tests/lang_elab_native_stack_depth.rs`
(three rows, their depths and comments).
Amended a third time 2026-12-22 on the ruling `evt_7dxhs2ddhgcdf`, corrected in
`evt_2ja3b3a4cqrxr`: also one native test file under `crates/ken-cli/tests/`,
with its fixtures and read-set row, for AC-7.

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

- **AC-5.** An arm is excused only by an index equation, never by the hidden
  result equation of a mutually recursive group. The ruling's four rows for the
  mutual pair have the outcomes it states. Reverting the `Bottom` guard brings
  back `E0060` on the complete match.
- **AC-6.** The ruling's census: for each program whose outermost match changed
  plan, acceptance, native build and output, and check time, old against new.
- **AC-7.** The matches that take the selector are chosen by what the coupled
  motive rebinds, for matches at every depth, unless the ruling's fallback
  applies.
  - `t1`, `t3` and `pair`, each called from a recursive function, build
    natively and equal `ken run`.
  - The two `Q` rows check with trust unchanged, outermost and inside a match.
  - Reverts, as corrected in `evt_2ja3b3a4cqrxr`: without the
    `goal_is_rebased` gate, `pair` is red. Without the gate and the `rebound`
    filter, `t1`, `t3` and `pair` are red. With only the indices and the
    scrutinee in `rebound`, both `Q` rows are red. Dropping only the filter
    reddens no known row; the handoff states that gap.

## Stop

Hand back if a repair needs a kernel change, if a landed row other than `p5` and
the four that the ruling names changes result, or if a source the base refused
with a user error becomes accepted. The stops in `evt_733r1djb8kb8c` and
`evt_7dxhs2ddhgcdf` apply too. A mutually recursive function that omits a
required arm is now refused on purpose.

Checks: 4 fired: the three programs are the Architect's measured rows; the
Steward did not run them. 7 fired: this WP is the sibling sweep of the
predecessor's fix. 8 fired: a kernel refusal is what the defect itself
produces, so AC-3 discriminates by span.
