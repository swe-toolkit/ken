---
id: RT-NATIVE-PLANNER-LISTS-ALL-CALLS-AGAIN
title: "The planner of the native compiler lists all calls of the program again for each answer that it follows, and plans the whole program three times: 490 of the 576 seconds of sort"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Research evt_69fc68p4z8pgr, 2026-12-31, asked by the Steward why dd and sort do not build natively, for the operator's ruling of that day: clear the common native refusals before linux ABI 2. L1."
---

# The planner does its work once

## Objective

Planning a program takes time in proportion to its size. `sort` spends less than
60 s there.

## Fixed inputs

- **Measured with samples of the stack,** `sort`, compiler of UNION-78: 576 s,
  of which the planner about 490.
- **About 185 s:** `emittable_call_edges` builds the whole list for each
  response owner (in `returned_vis_protocol_with`) and for each closure that
  crosses a boundary (in `boundary_continuation_result_authorization`).
- **About 175 s:** the paths of results are walked again, mostly from
  `let_body_environment`.
- **The program is planned three times.** By reading: lowering refuses a join as
  a number, and everything is planned again.
- **Growth** in `/workspaces/ken/tmp/research-ddsort.4Anf/`: `eees_arrange`,
  `a2` and `a3` with 1, 2 and 3 calls of `arrange`: 25, 62 and 134 s in the
  planner, for 21, 27 and 34 MB.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The three programs of the growth: the time in the planner grows no
  faster than the size of the program, and the third takes less than 30 s.
- **AC-2** (amended, `evt_56aphvm9mhzqa`). The object of each of 436 kept programs
  and 14 tools is octet for octet the same, or the refusal says the same. This
  package changes no plan.
- **AC-3.** The reason for the second and the third planning is in the handoff.
  If one can go without a change of a plan, it goes; otherwise it is named with
  its place.
- **No new store that can be out of date:** a list that is kept says what makes
  it invalid.
- **Mutation.** The kept list is not built again after a change of the plan: a
  row turns red, or the handoff shows that no such change can happen.

## Stop

- A plan would have to change.

Checks: 6 fired: the times are samples of one run each. 8 fired: the object is
compared, not the time alone.
