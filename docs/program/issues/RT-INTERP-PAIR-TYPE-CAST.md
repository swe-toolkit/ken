---
id: RT-INTERP-PAIR-TYPE-CAST
title: "ken run stops with \"program evaluated to an open hole\" when a checked program's match returns a pair cast at a changed index, even a pair of plain data such as Fin n × Nat. The kernel and the native build give the value. Mark pair types that erasure collapses, then cast through pairs"
status: merged
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [RT-INTERP-FUNCTION-TYPE-CAST]
blocks: []
github: null
origin: "Architect ruling evt_2hynfknb2qg5v on RT-INTERP-FUNCTION-TYPE-CAST (thr_59g3xq8qxqd8m): pairs leave that WP because an unmarked push returns a wrong value. L3 foundation. Steward-framed 2026-12-22."
---

# A cast between pair types evaluates

## Objective

`ken run` gives the kernel's value for a closed checked program that casts
between two pair types. The interpreter is the oracle for the native backend,
so a wrong value here is worse than a refusal.

## Fixed inputs (main `4c95d16ad`)

Rows are in `/workspaces/ken/tmp/pi-cast-ac0-4c95d16ad/rows/` and
`/workspaces/ken/tmp/arch-pi-cast-rows/`, each a `.decls` and an `.answer`.

- **r12**, a match that returns `Fin n × Nat`, is `Unknown` today. It has no
  function in it. r11 puts a function in the pair and is `Unknown` too.
- **Erasure stores a refined value `(x, proof)` as `x`**, and nothing marks
  the pair type as collapsed. When `x` is itself a pair, a plain pair push
  lines up the wrong components.
- **h01 separates right from wrong.** Its type is
  `((PP Zero) × (Fin n → Nat)) × Equal Nat Zero Zero`. The kernel gives 2; the
  Architect's trial push returned a closure. h03, the same pair without the
  proof, came out right, so ordinary pair rows cannot catch this.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Deliverable

AC-0 (Architect): how erasure marks a collapsed pair type, including inside
constructor field types, which are read unerased today, and how
`cast_reduce_in` uses the mark. Then the ring builds the marking and the pair
push together.

## Acceptance

- **AC-1.** r11, r12, p01, p02, p03, p06, p07, p12, h01, h02 and h03 each run
  to the kernel's value. h01's `Unknown` pin from the predecessor is replaced
  by its value.
- **AC-2.** Ignoring the mark in the pair push reddens h01. Removing the pair
  push reddens r12.
- **AC-3.** The native build of each row that builds natively gives the same
  output, and CI is green.

## Stop

Hand back if the mark needs a kernel change or a change to what the native
backend receives from erasure.

Checks: 8 fired: h03 passes under the wrong push, so AC-2 names h01. 4 fired:
the row results are the implementer's and the Architect's, not rerun here.
