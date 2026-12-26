---
id: LANG-NATIVE-LOOP-IGNORES-ITS-STEP
title: "A recursive procedure that takes a performing function and never calls it is refused natively, with a message that says its answer is kept as data"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-BIND-MATCH-ON-LISTED-CHILDREN]
blocks: []
github: null
origin: "language-implementer evt_56fdrexywdqz9, found beside LANG-NATIVE-BIND-MATCH-ON-LISTED-CHILDREN. Reproduced and reduced by the Steward. Steward-framed 2026-12-26."
---

# A loop may ignore the step it is given

## Objective

A program does not stop building natively because someone removed the last call of a
parameter. `ken run` accepts it.

## Fixed inputs

The programs are in `/workspaces/ken/tmp/stw-unused.GFhU/`, 19 lines, console only,
built with `/workspaces/ken/tmp/list-string/bin/ken-u`:

| Program | The procedure with the parameter `step` | Native |
|---|---|---|
| `r1` | recursive, never calls `step`, hands it to itself | refused |
| `r2` | recursive, calls `step` | builds, equal |
| `n1` | not recursive, never calls `step` | builds, equal |

- **The refusal:** E0079 `host_computation_as_data`, "the function passed at checked
  path .. performs a HostIO computation, but the callee keeps its answer as data".
  It points at the caller, and there is no answer to keep.
- `u1` and `b1` in `/workspaces/ken/tmp/language-listed/` are longer cases. With
  several such parameters, only those that are never called are named.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What the parameter's rule is when the only use
  is the recursive call itself. A step that one procedure of a cycle ignores and
  another keeps as data must still be refused.
- **AC-1.** `r1` and `u1` build and equal `ken run`. Both are red without the change.
  `r2` and `n1` stay green.
- **AC-2.** The program of AC-0 that must be refused is a row, and a mutation that
  accepts every parameter without a call turns it red.

## Stop

A program builds and differs from `ken run`: back to the Architect with the program.

Checks: 7 fired: all three programs were built and run by the Steward. 3 fired: no
waiting package has this refusal for a parameter without a call.
