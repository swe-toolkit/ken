---
id: RT-INTERP-STUCK-MATCH-IN-AN-EQUATION-SIDE
title: "ken run refuses to move a value along a proved equation when a side matches on a division by zero under another function's name, though native prints the answer"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-INTERP-EQUATION-SIDE-FAULTS]
blocks: []
github: null
origin: "The Architect's ruling evt_56b1ccpm95ccm, question 3, on foundation-implementer evt_64ntfdpq3taw0. Steward-framed 2026-12-27. L3."
---

# Two stuck matches may be the same

## Objective

`ken run` gives the answer that a native build gives when a value is moved with `J`
along an equation whose sides match on a division by zero and are written with
different functions.

## Fixed inputs (measured by foundation-implementer on a draft of the package before)

- **The program:** `match_other_head`, in
  `/workspaces/ken/tmp/fi-eq-side-ev/probe2/`. The sides are `pick x` and
  `choose x`, where `choose k = pick k` and `pick` matches on its argument, a
  division by zero. `ken check` accepts it, native prints 1, `ken run` stops with
  X0002.
- **The limit is wider than the head of a side.** `add_int (sel x) uni` against
  `inc (sel x)`, where `sel` matches on its argument, is refused too.
- **Why:** a match on a stuck value becomes a stuck value without content, so there
  is nothing to compare. A stuck primitive keeps its operands.
- **It fails closed.** No wrong value comes out. The types of ordinary casts have the
  same limit.
- The landed row `match_other_head` states the refusal and names this package.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What a stuck match keeps, and how its branches
  and captured values are compared; `push_mentioned_captures` compares codomains in
  such a way today. Two different matches on the same stuck value never agree.
- **AC-1.** The two programs print 1 in both lanes. The same limit in the type of a
  cast is lifted, or stated with its row.
- **AC-2.** Rows that stay refused, from postulated equations: two matches that
  differ in one branch, and two that differ in one captured value. **Amended
  2026-12-28** (Architect `evt_7c248fyfqqgm7`): a captured function counts here as a
  bare one does. Where the caller does not compare functions, two matches that differ
  only in a captured function pass, as the two functions alone already pass; where
  the parameter decides what moves, they are refused. Rows show both, and one that
  differs in a value beside the function.
- **AC-3.** The comparison stays linear in the depth of the types; the row that
  counts compared pairs does not move.
- **Mutation.** Two stuck matches that agree without a look at their branches: AC-2
  turns red. CI is green.

## Stop

- The comparison needs the kernel's conversion at run time.

Checks: 8 fired: the first program differs from its accepted sibling in the name of
a function alone, so the name decides, not the division.
