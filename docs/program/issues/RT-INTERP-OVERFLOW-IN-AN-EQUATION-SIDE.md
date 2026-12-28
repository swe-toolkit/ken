---
id: RT-INTERP-OVERFLOW-IN-AN-EQUATION-SIDE
title: "ken run refuses to move a value along a proved equation when a side overflows a fixed-width sum under another function's name, though native prints the answer"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-INTERP-EQUATION-SIDE-FAULTS]
blocks: []
github: null
origin: "Adversary evt_2817d04gqgw70, finding 1 (hunt of UNION-30). Steward-framed 2026-12-28. L3."
---

# Two overflows of the same sum are the same

## Objective

`ken run` gives the answer that a native build gives when a value is moved with `J`
along an equation whose sides overflow a fixed-width operation and are written
with different functions.

## Fixed inputs

- **The programs:** `int8-overflows`, `uint8-overflows` and
  `int8-second-names-the-first`, in
  `/workspaces/ken/tmp/adversary-scratch/overflow-in-an-equation-side/` (`run.sh`,
  output in `u30.txt`). The sides are `add_int8 a b` and `sum8 a b`, where `sum8` is
  another name for `add_int8`. `ken check` accepts each, native prints 1, `ken run`
  stops with X0002.
- **Why:** in a type, a division by zero becomes a stuck value that keeps its
  operation and operands (`StuckPrim`, `eval/machine.rs:1055`). The checked
  fixed-width operations return a bare `Neutral` on overflow, so there is nothing
  to compare (`checked_binop_i8` and those after it, up to `checked_neg_i64`).
- **`spec/40-runtime/42-evaluation.md` §3.2** speaks of any partial primitive applied
  outside its domain.
- **It fails closed.** No wrong value comes out, and it was so before UNION-30.
- `RT-INTERP-STUCK-MATCH-IN-AN-EQUATION-SIDE` is a different limit: a match in a
  side. The two can be built in either order.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

In a type, every primitive that has no answer for its operands is stuck with its
operation and operands. The list is taken from the code, and the handoff names each
one that is left out, with the reason. Outside a type nothing changes.

## Acceptance

- **AC-1.** The three programs print 1 in both lanes. One more row for each other
  kind of operation on the list: a subtraction, a product, a negation, and what else
  the list holds.
- **AC-2.** Rows that stay refused, from postulated equations: two sums that differ
  in one operand, and a sum against a product with the same operands.
- **AC-3.** An overflow in a value, not in a type, does what it does today.
- **Mutation.** Two stuck operations that agree without a look at their operands:
  AC-2 turns red. CI is green.

## Stop

- A primitive that is stuck today would get a value.

Checks: 2 fired: the primitives that get stuck were listed by the Adversary in
`prim_reduce_inner`; the list is to be confirmed. 8 fired: the same program without
an overflow prints 1 in both lanes, so the overflow decides.
