---
id: RT-INTERP-TYPE-ARGUMENT-FAULTS
title: "ken run stops with 'zero divisor' when the division stands only in a type that a program passes as an argument. Native prints the proved answer. A type passed as an argument must not fault"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-INTERP-TYPE-COMPARISON-FAULTS-AND-STOPS-SHORT]
blocks: []
github: null
origin: "Architect evt_49xr32ghgj5fr, point 4, from Adversary evt_28ca443dws8eh. Reproduced by the Steward 2026-12-25."
---

# A type passed as an argument does not fault

## Objective

`ken run` and a native build give the same answer when a type argument mentions a
division by zero that no value computes.

## Fixed inputs

`/workspaces/ken/tmp/stw-typearg.hH54`, main `5ae3c283a` content. `ken check`
accepts every program and proves the answer to be 1.

| Program | The type is an argument of | `ken run` | Native |
|---|---|---|---|
| `own_carried` | a constructor | exit 101, `div_int has zero divisor` | 1 |
| `own_top` | a constructor, under a cast | the same | 1 |
| `in_the_value_older` | a constructor, in a pair | the same | 1 |
| `z_list_top` | `Cons` and `Nil`, under a cast | the same | 1 |
| `plain_function` | an ordinary function | the same | 1 |
| `value_argument` (control) | none: an `Int` argument divides by zero | the same | traps |

- **Cause.** The evaluator forces every argument that is not a proof, types too.
  Native erases types.
- `RT-INTERP-TYPE-COMPARISON-FAULTS-AND-STOPS-SHORT` adds `EvalStore::in_type`:
  under it, a division by zero is stuck, as in the kernel. It sets the flag only
  for the types that a cast compares.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Which positions count as a type, read from the
  checked types and not from the form of the term: a constructor's and a
  function's type argument, a type family passed as an argument, and a `let` that
  names a type. Whether the flag is the repair, and whether chapter 42 §3 of the
  spec needs a sentence.
- **AC-1.** The first five programs print 1 in both lanes, one row each.
- **AC-2.** `value_argument` still faults in both lanes, and so does a value
  argument that stands beside a type argument with the same division.
- **AC-3.** A constant first read inside a type and later as a value still faults at
  the second place.
- **AC-4.** The repair removed at each position it covers reddens a named row. CI
  is green.

## Stop

- A position can be told to be a type only by running it.

Checks: 4 fired: all six programs were run in both lanes. 8 fired: the control with
a value argument faults in both.
