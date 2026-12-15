---
id: LANG-CONVOY-DEPENDENT-MOTIVE-BODY-VIEW
title: "decision_min refuses at stage 4 with unsupported_dependent_motive: once normalization finishes, the checked-core body view rejects the convoy method shape that normalization produces. Accept that shape so decision_min native-builds and runs at rc 12"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BUILD-DECISION-NORMALIZATION-COST]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Steward disposition on BUILD-DECISION-NORMALIZATION-COST (Architect A1-A3 evt_26zrkx1nvt05p): rc 12 and the stage-4 body view move to this node. Steward-filed per COORDINATION section 2."
---

# The checked-core body view accepts the dependent-motive convoy

## Objective

decision_min native-builds and exits 12, equal to `ken run`. The
datagram witness moves past the stage-4 refusal to its next measured
line.

## Settled inputs (BUILD-DECISION exact tip; anchors re-checked at release)

- **The refusal.** After BUILD-DECISION, decision_min returns under the
  cap and refuses exactly at the stage-4 `unsupported_dependent_motive`
  body view, `checked_core.rs` near :4660 and :4674.
- **The shape.** The convoy method that normalization produces for
  `decide_member`'s dependent motive.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The body view and whatever erasure and lowering it then needs for this
shape, with rows. No kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before code).** Rule the accepted shape, its
  boundary against shapes that stay refused, and the edit set.
- **AC-1.** decision_min as a row, exec = run at rc 12. The datagram
  witness reports its next first error. Reverting the accepting arm
  returns decision_min to `unsupported_dependent_motive`; restore it
  byte-identically.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- The shape needs a kernel, surface or runtime representation change.
  Return to the Architect.

## Symptom inventory

§1a count 2 (Architect `evt_45e12b30k0q3t`; next trigger 3). D0.4
measured, non-advancing; repair R3a-R3c ruled at `evt_4sz59w7p2e9wn`
(an inert immediate fills an erased constructor field's slot, atop
`bab6a14af`). Count 1: Architect
`evt_7p31j6cz1q90`, D0 measurement first, repair boundary `omega_erasure.rs`
plus `compiler_driver.rs` :2840-2960. The datagram app's E0084
`idle_events` marker is its own open boundary, not an acceptance row here.

1. native erasure walk (`normalize_runtime_body` → `infer_node` →
   `reascribe_motives`) exhausts the 256 MiB worker stack on the newly
   admitted ParameterIrrelevantDependent body — keyed on term depth
   under the per-node reascription fallback (finite vs unbounded
   unmeasured).
2. Ω-classified subterm reaches a computational lowering arm in
   decide_member once normalization terminates (A1 E0079, bab6a14af) —
   keyed on the subterm's position: a constructor field
   (`IdAbsent` field 0, `lower_constructor_application`, D0.4)
