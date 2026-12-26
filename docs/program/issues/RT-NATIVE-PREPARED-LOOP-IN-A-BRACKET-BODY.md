---
id: RT-NATIVE-PREPARED-LOOP-IN-A-BRACKET-BODY
title: "Several steps and then a loop, all inside the body of a bracket, are refused natively: either an internal error (no runtime binding), or an owner and its context that each wait for the other"
status: ready
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-LOOP-BRACKET-AFTER-PREPARATION]
blocks: []
github: null
origin: "Architect evt_3fkzvjxp4t998, from the program `outer` of runtime-implementer. Reproduced by the Steward. Steward-framed 2026-12-26."
---

# Prepare, then loop, while a resource is open

## Objective

A program that opens a resource, performs a few steps of which the first can fail,
and then loops, builds natively. Every server that holds a buffer or a socket while
it prepares and serves has this shape.

## Fixed inputs

The programs are in `/workspaces/ken/tmp/stw-outer.1iaS/`, 45 lines at most, console
and `withBuffer` only. Each has an outer `withBuffer` whose body performs `run`.
Built with the LOOP-BRACKET prototype (`/workspaces/ken/tmp/loopbr/bin/ken-proto`)
and with the compiler of `9688da456`:

| Program | What `run` does | Prototype | `9688da456` |
|---|---|---|---|
| `outer_nb` | three prints, then a loop that prints | N0003 | N0003 |
| `outer` | three prints, then a loop with a bracket | N0004, realization graph | N0004, older text |
| `outer_one_nb` | one print, then the loop that prints | builds, equal | not built |
| `outer_one` | one print, then the loop with a bracket | builds, equal | not built |

- **N0003:** "Var: no runtime binding for index 1". That is an internal error, not a
  stated limit.
- **N0004:** "the finished generated-Result realization graph is not closed"
  (`lowering/units.rs:15077`). The owner and its context each wait for the other.
- In every program the first print's answer is matched, so it can stop early.
- No program of this shape is known to run wrongly.
- **Not measured:** whether both refusals have one cause.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The cause of each refusal, and whether they are
  one repair or two. If two, `outer_nb` goes first and the other gets its own node.
- **AC-1.** `outer_nb` and `outer` build and equal `ken run`: output, exit code, and
  the order of acquire and release. Both are red without the change.
- **AC-2.** `outer_one` and `outer_one_nb` are rows and stay green. So is a form in
  which the first print fails and the outer resource is released.
- **AC-3.** The rows of RT-NATIVE-LOOP-BRACKET-AFTER-PREPARATION stay green.

## Stop

A program builds and then traps or differs from `ken run`, or a release is lost or
comes in another order: back to the Architect with the program.

Checks: 7 fired: `outer` and `outer_nb` were built by the Steward with both compilers
and refused, `outer_one` and `outer_one_nb` with the prototype, equal to `ken run`.
3 fired: two landed packages have these texts, for other shapes, and both are merged.
