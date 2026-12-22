---
id: LANG-LET-BARE-TYPE-PARAMETER-UNIVERSE
title: "A let that names a bare Type parameter is refused on a universe level when an obligation follows it"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-LET-VALUE-LOST-IN-OBLIGATION-GOAL]
blocks: []
github: null
origin: "Architect evt_4x5q4dz2jfscn, split from LANG-LET-VALUE-LOST-IN-OBLIGATION-GOAL (ruling evt_rf57gj8c1r02). Steward-framed 2026-12-22. No catalog source needs it, so it ranks after the lane's other work."
---

# A let over a bare type parameter

## Objective

With `a : Type` in scope, `let o : Type = a in y / z` checks as it does with
`a : Type 0`.

## Fixed inputs

- Today it fails with `Type 0` against `Type u0`. Writing `a : Type 0` avoids
  it.
- `LANG-TYPE-POSITION-ARGUMENT-SORT` and `LANG-EQ-SUGAR-ENDPOINT-SORT` have the
  same symptom at other sites. Whether the cause is the same is not known.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect).** From a trace of where the level is chosen: whether one
  repair covers this site and the two above, and which node carries it.
- **AC-1.** The program is accepted with the same obligation as its `Type 0`
  twin, and a twin at a wrong level stays refused.
- **AC-2.** Reverting the repair reddens AC-1. CI is green.

## Stop

Hand back if the repair needs a kernel change.

Checks: 3 fired: the two frames with the same symptom name other sites.
