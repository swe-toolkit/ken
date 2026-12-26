---
id: RT-NATIVE-PRIMITIVE-ELEMENT-LIST-BORROWED-LANE
title: "A native build refuses a program that parses an argument through bytes_to_list and then uses the number after a host call in a bracket: a List UInt8 still gets a borrowed leaf it can never take, and the rest of the program is lowered into a dead block"
status: ready
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BORROWED-LANE-CHECKED-TYPE, RT-NATIVE-PRINT-THEN-THAW-LIST-OWNER]
blocks: []
github: null
origin: "Adversary evt_5m42ndhmc0sza on c4ab47dc3, older than that landing. Client: every native tool that parses a numeric option. L1b verify, operator 2026-11-27. Steward-framed 2026-12-22."
---

# A list of a primitive type leaves the borrowed lane

## Objective

A native program that parses a number from `bytes_to_list` of an argument, and
uses it after a host call inside a bracket, builds and equals the interpreter.

## Fixed inputs (main `c4ab47dc3`)

- **Reported, not rerun by the Steward.** The event gives programs A and B in
  full. `ken run` accepts both. `ken native-build` refuses both with internal
  N0004: A with `a memory proof's dependent instruction is unreachable`, B with
  `a finished Result function has an uncertified status-zero terminal`.
- **It needs the parts together.** These build: A without the bracket, a parser
  whose number is unused after the host call, the same parse through
  `bytes_at`, and a plain fold of the list.
- **Read at this main.** The admission in
  `crates/ken-elaborator/src/erasure.rs` (near line 10035) excludes a list only
  when `checked_type_rigid_family_head` finds an inductive head. That function
  returns none for a constant, because a definition can unfold, and `UInt8` is
  a primitive constant.
- **Read at this main.** For a borrowed operand, the scalar route in
  `lowering/core/primitive.rs` (near line 430) emits an abort, switches to a
  block with no predecessor, and keeps lowering there. The report says the
  finished-code checks then meet recorded sites that nothing reaches.

If a fixed input is false on the landed base, stop and report the mismatch.

**Carried by `RT-NATIVE-STRING-FROM-A-LIST-ELEMENT`** (Architect,
`evt_15e51cbransbj`): one rule in erasure repairs both. Nobody builds this package
unless a program of AC-1 still stops after that one.

## Order of work

1. Reproduce A and B, and count the hits on the dead-block line for each.
2. **AC-0 (Architect).** Where the repair goes: a head that is an opaque
   primitive also leaves the borrowed lane, or lowering stops emitting after
   the abort, or both. It says which other primitive element types are covered,
   and how a primitive is told from a definition that can unfold.
3. The ring builds the ruling.

## Acceptance

- **AC-1.** A and B build, and equal the interpreter for an argument that
  matches and for one that does not. So does `br_dir`, in
  `/workspaces/ken/tmp/listhead/p/`, which reads the clock and then matches on
  `bytes_to_list` directly (`evt_77zvvqnm7m5zh`).
- **AC-2.** A program over `argv` and one over a generic list keep the borrowed
  lane they use today.
- **AC-3.** Reverting the repair reddens AC-1 with the two texts above. CI is
  green.

## Stop

Hand back if the repair needs a kernel change, or if a different first refusal
stands behind this one.

Checks: 3 fired: no issue file covers a primitive element type. 4 fired: both
code sites were read on this main; the programs were not rerun.
