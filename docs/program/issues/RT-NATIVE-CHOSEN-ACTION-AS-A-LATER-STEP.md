---
id: RT-NATIVE-CHOSEN-ACTION-AS-A-LATER-STEP
title: "While a resource is open, a step whose action is chosen by a match is refused natively when it comes after a checked step"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-SAME-OPERATION-IN-ITS-OWN-ARM]
blocks: [RT-NATIVE-BRACKET-ARM-BESIDE-A-STEP, RT-NATIVE-LOCAL-RESPONSE-DRIVE-UNREACHED]
github: null
origin: "Architect evt_7jqsndn1cgqyh, reviewing RT-NATIVE-SAME-OPERATION-IN-ITS-OWN-ARM. Steward-framed 2026-12-26."
---

# A chosen action after a checked step

## Objective

In the body of a bracket, a `host_bind` whose action is `match c { True ↦ write a;
False ↦ write b }` builds after a checked step and equals `ken run`.

## Fixed inputs

- Programs and script: `/workspaces/ken/.scratch/arch-sameop/` (`p.sh`).

| Program | The chosen action is | Native |
|---|---|---|
| `action` | the second of three steps | refused |
| `action_last` | the last step | refused |
| `action_chk` | a step whose answer is checked | refused |
| `action_first` | the first step | refused, N0001, "PendingCallAdmission: refused pending call: UnsupportedRouteEdge" |
| `branch` | the choice stands around the whole `host_bind` | builds, equal |

- **The refusal** of the first three: "a handler-owned Deferred response has no
  planned resumption". The compiler of `69039e4e6` refuses the same programs,
  with "no runtime binding for index 1". So it is not new.
- **`action_first` may have another cause.** AC-0 says whether it belongs here.
- `RT-NATIVE-CHOSEN-ACTION-THEN-RECURSIVE-CALL` is about an action taken out of a
  constructor before a recursive call. No constructor holds the action here.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0.** Name the place where the chosen step loses its resumption, and take the
  repair to the Architect before it is built out.
- **AC-1.** `action`, `action_last` and `action_chk` build and equal `ken run` for
  an argument that takes each arm, with standard output normal and full. So does
  `action_first`, or its handoff names its own cause.
- **AC-2.** The two arms may hold different operations: a write and a flush, and a
  write and a `host_pure`. A row each.
- **AC-3.** Taking the repair out reddens AC-1's rows. The rows of
  `RT-NATIVE-SAME-OPERATION-IN-ITS-OWN-ARM` stay green. CI is green.

## Stop

- The repair needs a step to be performed whose arm was not chosen.

Checks: 7 fired: the Architect ran the five programs with both compilers; the
Steward did not run them again. 3 fired: no landed frame names this refusal text
for a choice between two actions.
