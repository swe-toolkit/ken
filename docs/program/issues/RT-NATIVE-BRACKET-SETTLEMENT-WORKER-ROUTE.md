---
id: RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE
title: "Under the 7d census bracket_rows and one_specialization enter K as a worker, and the bracket settlement has no Worker entry. Route a worker-entered K through the settlement so that one S has exactly one K entry, and reach close"
status: ready
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY]
blocks: [RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY]
github: null
origin: "CAPACITY 7e D0 returned arm E2 (Architect evt_2jvpf0acxg0pw on runtime-leader evt_3qjemqd1sqkb9). Under the Steward's pre-decision evt_1381jqhdqyzt7 the bracket worker route splits out of CAPACITY, which closes on 7b-7d with AC-1 narrowed for the three rows. Steward-framed 2026-12-16. Narrowed 2026-12-17 to the single-K-entry rule for bracket_rows and one_specialization; line_service and supervisor move to RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY (Architect evt_1rak68dtttdkf)."
---

# Route a worker-entered K through the bracket settlement

## Objective

bracket_rows and one_specialization pass the bracket settlement and reach
`close`, with exactly one K entry for each S. line_service and supervisor
are out of scope: they keep their current brackets.rs:478 pins, and their
close pass and native parity move to
RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY.

## Settled inputs (measured at `98dc46f44`, Architect `evt_2jvpf0acxg0pw`)

- **The wall.** CAPACITY inventory entry 16: the planner places one region
  per row at `k_emission_placement` (brackets.rs:314), builds K-transfer
  claims only for a template-only K body (brackets.rs:330), and has no
  Worker entry at the settlement (bracket_emission.rs:152). The 7d census
  no longer grants the template-only disposition. 7d is kept as built, and
  K stays executable (`evt_7wj1gq3jm7v0n` items 1 and 2).
- **Arm E2.** In all 21 refusing regions (bracket_rows 1, line_service 11,
  supervisor 9), a merge or resume claim lies outside K's body.
- **Resume can lie outside the settlement's own function:**
  - line_service: resume 3781 is only in 4093/F41, while the placement
    body is 4001; merge 3952 is in both 4001/F40 and 4093/F41.
  - supervisor: resume 3011 is only in 3700/F47; merge 3208 is in the
    placement body 3237/F37 and four enclosing bodies.
  - bracket_rows: merge 994 and resume 820 are both in unit body 1103/F7,
    which contains S.

  A worker-entered K therefore delivers its outcome to a merge in the
  settlement's function, then to a resume in an enclosing function: a
  continuation across the settlement function's return, not a local call
  and return.
- **Placements.** line_service has 11 Specialization placements (2-12),
  supervisor 9 (33-97). One region instance per lowering placement.
- **Disposition readers (M5).**
  - Template arm only: continuations.rs:8603, continuations.rs:9258,
    units.rs:2247, brackets.rs:330, fusion.rs:2093, closure.rs:1725,
    closure_arguments.rs:2221.
  - Both arms: closure_arguments.rs:1328, units.rs:1923.
  - Executable arm: units.rs:439, units.rs:473. Test only: fusion.rs:3380.

  Any design that gives a worker-entered body a template-only consumer
  covers all seven template-only readers.
- **Research rule** (`evt_1f89aq2j9a6gj`): a continuation entered from
  outside its defining function is a function.

## Settled inputs (M1 and M2, WIP `ca9f06468`, change A reverted, B kept)

- **The design rule** (Architect `evt_1rak68dtttdkf`): one S has exactly
  one K entry. Where a placed CS's projected edge names S's construct
  origin and the same W, that edge is the planner's checked K entry, and
  B's Worker arm must not make a second one.
- **The wall.** bracket_rows settles at CA(0)/F8 with entry `Worker(CA(2))`;
  the refusing edge is 1000/1092/CS(2) at the core.rs:14157 detached seat
  (one_specialization: CA(1), CS(1), 972/1064). It persists with A
  reverted, so it is B's own wall.
- **M2 (`evt_35pad5gy5fhkq`).** B's Worker arm calls the raw CA(2) worker
  (funcid54), not CS(2)'s function (funcid60), which has no emitted caller.
  No eliminator handed to `continue_joined_operand` carries the edge, and
  W's body 986 is also entered four times through CC(2) under the fold-64
  eliminator. This is neither pre-ruled branch X nor Y; the Architect
  rules the edit on this return.

## Order of work

1. D0, M1 and M2 are done (log-only).
2. Implement the edit the Architect rules on the M2 return, and no other
   production change.

## Acceptance

- **AC-1.** bracket_rows and one_specialization pass bracket_emission.rs:152
  and the core.rs:14157 detached seat and reach `close`. A log-only
  receipt shows one K entry per S on each row. line_service and supervisor
  keep their current brackets.rs:478 pins, green and unchanged.
- **AC-2.** The mutation that drops the Worker entry reproduces the
  bracket_emission.rs:152 refusal on bracket_rows. The mutation that
  restores a second K entry for one S reddens bracket_rows and
  one_specialization.
- **AC-3.** The C4 durable row from CAPACITY item B stays green on both
  arms. Every new test file has its `scripts/ci-read-sets.tsv` row, and
  CI is green.

## Stop conditions

- D0 shows that a worker-entered K cannot reach the resume without a new
  continuation kind: stop to the Architect.
- A new first refusal after the bracket settlement on bracket_rows or
  one_specialization: a hard stop, counted on this WP's own §1a.
- The ruled edit moves line_service's or supervisor's first refusal off
  brackets.rs:478: report it; that row is the follow-on's.
- Any change to 7d's census, agreement check, pin or the core.rs backstop:
  stop to the Architect.

## Hard-stop inventory

§1a count 1 (`evt_1cqc39z1rkpb6`). Inventory entries are on
`thr_4vzj1t7dy9ws1`.
