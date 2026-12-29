---
id: RT-NATIVE-BUFFER-OR-WRITE-AFTER-A-WRITE-IN-A-BUFFER
title: "A program that writes a line inside a buffer, then opens a second buffer or writes another line, is refused natively: plain Match branches declare different recursive body units"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-ARM-BESIDE-A-STEP]
blocks: []
github: null
origin: "Architect evt_7ywbvdve241v9, section 5; the text was met first in p1-C (verify-implementer evt_6fjct06efx0ky). Steward-framed 2026-12-28. L1b."
---

# A second buffer, or a line, after a first line

## Objective

A program that, inside a buffer, writes a line, then opens a second buffer in one
case and writes another line in the other, and then goes on, builds natively and
equals `ken run`.

## Fixed inputs

- **The program:** `/workspaces/ken/.scratch/arch-beside/v/lead2.ken`. It is refused
  with N0003, "plain Match branches declare different recursive body units"
  (`lowering/core.rs`). `lead2u`, which does not look at the first write's answer, is
  refused with the same words.
- **Its neighbour builds:** `once_outer` with a write before the choice, in
  `/workspaces/ken/tmp/arm/p/`. There a bind stands around the `withBuffer` of the
  arm; in `lead2` the arm is the `withBuffer` itself. It is not shown that this
  decides it.
- **`p1-C`** in the same folder gives the same words. There the step closes a pipe
  in a child's body. Whether the cause is the same is not known.
- `RT-NATIVE-BRACKET-ARM-BESIDE-A-STEP` leaves all of them refused: the bind over
  the choice follows a step that is stored as data, and performing the choice there
  gives a wrong run (`m-arm-bracket`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Why the two arms ask for different bodies; the
  smallest change of `lead2` that builds; whether `p1-C` has the same cause; the
  repair.
- **AC-1.** `lead2` and `lead2u` build and equal `ken run` for the arguments that
  take each arm, in output, exit and the order of the host's calls. With one cause,
  `p1-C` does too; otherwise it stays refused with its row.
- **AC-2.** `m-arm-bracket` and `m-inner-bracket` keep their answers.
- **AC-3.** No program of the 264 that BRACKET-ARM-BESIDE-A-STEP compared is newly
  refused, and the handoff names each whose object changes.
- **Mutation.** The new condition off: AC-1 is refused again. CI is green.

## Stop

- Two bodies would have to share one answer, and one of them has none.

Checks: 4 fired: the Architect ran `lead2` and `lead2u` with and without the repair
of the package before; both are refused. 9 fired: the bind around the arm is one of
several differences to `once_outer`, so it is not given as the cause.
