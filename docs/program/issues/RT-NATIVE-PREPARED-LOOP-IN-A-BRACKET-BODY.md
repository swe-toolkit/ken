---
id: RT-NATIVE-PREPARED-LOOP-IN-A-BRACKET-BODY
title: "Inside the body of a bracket, a step whose failure is matched, then one more step, is refused natively with an internal error (no runtime binding)"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-LOOP-BRACKET-AFTER-PREPARATION]
blocks: []
github: null
origin: "Architect evt_3fkzvjxp4t998, from the program `outer` of runtime-implementer. Reproduced by the Steward. Steward-framed 2026-12-26; reduced to one program the same day (Architect evt_3by58h506bqpv)."
---

# Prepare, then loop, while a resource is open

## Objective

A program that opens a resource, performs a few steps of which the first can fail,
and then loops, builds natively. A server that holds a buffer or a socket while it
prepares and serves has this shape.

## Fixed inputs

The programs are in `/workspaces/ken/tmp/stw-outer.1iaS/`, 45 lines at most, console
and `withBuffer` only. Each has an outer `withBuffer` whose body performs `run`.
Built with the final compiler of RT-NATIVE-LOOP-BRACKET-AFTER-PREPARATION
(`/workspaces/ken/tmp/loopbr/bin/ken-final`):

| Program | What `run` does | Result |
|---|---|---|
| `outer_nb` | three prints, then a loop that prints | refused, N0003 |
| `outer` | three prints, then a loop with a bracket | builds, equal |
| `outer_one_nb` | one print, then the loop that prints | builds, equal |
| `outer_one` | one print, then the loop with a bracket | builds, equal |

- **No loop is needed** (verify-implementer, `evt_7d58baw2mepvq`). `c1` prints,
  stops if that print failed, and prints once more, all in one bracket body, and
  is refused with the same text. Ten neighbours, each with one change, are in the
  same table; six of them build. Programs in `/workspaces/ken/tmp/prep/p/`.
- **N0003:** "Var: no runtime binding for index 1". That is an internal error, not a
  stated limit. The compiler of `9688da456` gives the same text.
- In every program the first print's answer is matched, so it can stop early.
- No program of this shape is known to run wrongly.
- **`datagram_probe` does not need this.** Its client half was refused in two
  places of a like shape on an unfinished compiler (research,
  `evt_5038n6f18tgd9`); the whole program builds with LOOP-BRACKET and
  LOOP-WITH-A-NEXT.

- **`RT-NATIVE-SAME-OPERATION-IN-ITS-OWN-ARM` is the same defect and is delivered
  here** (verify-implementer, `evt_1p8ty0wgg9ys0`). `perform_response_at_source`
  (`lowering/core.rs`) looks one wrapper deep for an operation. A console
  operation has two and a clock or entropy operation three, so its operands are
  read from the wrong place.
- **A second fault stands behind it.** A step that this code drives, followed
  directly by another step, builds and then traps. Two programs do so today:
  `j1` (clock, check, clock, clock) and `j2` (clock, check, clock, print), where
  `ken run` exits 5. The repair of the first fault alone would turn `outer_nb`
  from a refusal into a trap, so both land together.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The cause of the refusal.
- **AC-1.** `c1` and `outer_nb` build and equal `ken run`: output, exit code, and
  the order of acquire and release. Both are red without the change.
- **AC-1b.** `j1`, `j2` and the programs of the other frame's acceptance build and
  equal `ken run`.
- **AC-2.** `outer`, `outer_one` and `outer_one_nb` stay green as rows. So does
  a form of `outer_nb` in which the first print fails and the outer resource is
  released.
- **AC-3.** The rows of RT-NATIVE-LOOP-BRACKET-AFTER-PREPARATION stay green.

## Stop

A program builds and then traps or differs from `ken run`, or a release is lost or
comes in another order: back to the Architect with the program.

Checks: 7 fired: all four programs were built again with the final compiler; one is
refused and three equal `ken run`. 3 fired: two landed packages have this text, for
other shapes, and both are merged.
