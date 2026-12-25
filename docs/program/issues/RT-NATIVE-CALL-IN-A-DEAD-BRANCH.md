---
id: RT-NATIVE-CALL-IN-A-DEAD-BRANCH
title: "native-build refuses a program whose only call of a loop stands in a branch that is settled while the program is elaborated, when the loop's bind starts with a match (E0079)"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: []
blocks: [LANG-PRELUDE-BOOL-OPERATIONS-DERIVED]
github: null
origin: "runtime-implementer evt_15j530w3ja79w, from the red CI run of LANG-PRELUDE-BOOL-OPERATIONS-DERIVED. L1 (operator 2026-08-09). Steward-framed 2026-12-25."
---

# A loop that is called only from a dead branch

## Objective

A program that calls a loop only in a branch which can never be taken builds natively
and equals `ken run`.

## Fixed inputs (main `fe37bfba2`)

- **The refusal:** `E0079`, "unsupported checked-core expression lowering for
  decl:native-program::loop [checked_computational_ih_slot_unconsumed]: not every
  supplied computational IH slot template was consumed exactly once".
- **The program:** `/workspaces/ken/tmp/bool-red/refused_on_main.ken`. `ken run` ends
  with exit 5. It takes both halves: a recursive procedure whose bind starts with a
  match that is still undecided, and a call of it only under `match leq_int (1 : Int)
  (0 : Int) { True ↦ loop ...; ... }`.

| Program | Native |
|---|---|
| the call in the dead branch of a `leq_int` of two literals | refused |
| the call in the dead branch after a bind of a known answer, with or without a bracket around it | refused |
| the same loop called live, or never called | builds, equal |
| the call in the dead branch, but the loop's bind starts with a plain effect | builds, equal |

- **The Boolean package** turns the landed fixture `r1_readat_zero.ken` into this
  shape: a read with a window of length 0 settles to the end of the file, and the
  only calls of its loop are behind it. The fixture builds on main today.
- **A lead, not measured:** the declaration counts as used because the dead branch
  names it, and is then never lowered.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, ruled** (`evt_6fsmwt1vh6145`). The check does not change. The closure is
  taken again from the normalized bodies, where the dead branch is already gone, so
  templates, bracket regions and lowering have the same owners. The ruling gives the
  code, the rows, the two mutations and the binaries.
- **AC-1.** Every program of the table builds and equals `ken run`, and so does
  `r1_readat_zero` with the conversion of the Boolean package.
- **AC-2.** The check still refuses a slot that is really left over in code that is
  lowered. If no program can show that, the handoff says so and a unit row does it.
- **AC-3.** The repair undone reddens the first row with the text above. The sweep of
  the 739 programs finds none newly refused, stopped or different. CI is green.

## Stop

- The repair would let a declaration be called that was never lowered.

Checks: 3 fired: the text was searched for in all issue files; one other node names
it, for a lost fault in an unread `let`. 8 fired: each half of the shape alone
builds.
