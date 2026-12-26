---
id: RT-INTERP-TYPE-COMPARISON-FAULTS-AND-STOPS-SHORT
title: "ken run stops with 'zero divisor' on a division that only a type mentions, where it answered before, and it refuses a list of pairs whose element type is written out instead of named. Repair both in the comparison of types"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-INTERP-PAIR-TYPE-AGREEMENT]
blocks: []
github: null
origin: "Adversary evt_28ca443dws8eh, findings 2 and 3, on 72dba250f. Reproduced by the Steward 2026-12-25."
---

# Comparing types neither faults nor stops short

## Objective

`ken run` gives the kernel's value for a cast between pair types, whatever its
types compute under their binders and however the types are written.

## Fixed inputs

`/workspaces/ken/tmp/adversary-scratch/type-comparison-faults/run.sh KEN`. `ken
check` proves each answer to be 1, and native prints 1 for the first and fourth.

| Program | `5ae3c283a` | main `72dba250f` |
|---|---|---|
| `behind_a_function` | 1 | exit 101, `div_int has zero divisor` |
| `control_no_zero` | 1 | 1 |
| `in_the_value_older` | exit 101 | exit 101 |
| `stuck_first_part_inline` | `X0002`, open hole | the same |
| `stuck_first_part_named` | `X0002` | 1 |
| `stuck_function_argument_inline` | `X0002` | the same |

- **The fault.** The cast calls `types_equal` before anything else
  (`eval/machine.rs`, `Kont::Cast`), and that evaluates the types under their
  binders (`push_codomain_values`, `eval.rs`). The program reads only the first
  part of the pair, which needs no such type.
- **The refusal.** Where the evaluated parts are stuck, `push_codomain_values`
  goes on only for a named head with arguments (`named_spine`). A pair or function
  type written in place has no name, so it does not compare the two parts.
- `in_the_value_older` faulted before too: there the value carries the type.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** How the comparison meets a fault in a type
  (it may not answer "equal" because of one), whether the cast by parts comes
  first, and whether `in_the_value_older` is in reach here or is another defect.
  **Ruled** in `evt_49xr32ghgj5fr`, reference `f9d0720c4`: under a flag set for the
  types a cast compares, a division by zero is stuck; types written in place are
  compared part by part. `in_the_value_older` is
  `RT-INTERP-TYPE-ARGUMENT-FAULTS`.
- **AC-1.** `behind_a_function` and both inline programs give 1 in both lanes, and
  the two that pass today still do.
- **AC-2.** A pair type and a function type nested two deep, written in place, give
  the kernel's value too.
- **AC-3.** Types that the kernel tells apart are never taken as equal; the rows of
  the pair-type package pass unchanged.
- **AC-4.** One mutation for each repair reddens a named row. CI is green.

## Stop

- A fault in a type can be avoided only by comparing types as text.

Checks: 4 fired: all six programs were run on both compilers. 8 fired: the control
without a zero divisor, and the named twin, pass on main.
