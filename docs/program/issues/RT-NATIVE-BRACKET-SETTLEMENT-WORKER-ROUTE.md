---
id: RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE
title: "Bracket settlement planning lowers K only at the K call's emission placement and has no Worker entry, but under the 7d census bracket_rows enters K as a worker and line_service and supervisor lower S inside W's function, with resume outside the settlement's function. Route a worker-entered K through the settlement, one region per lowering placement, and reach close"
status: ready
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "CAPACITY 7e D0 returned arm E2 (Architect evt_2jvpf0acxg0pw on runtime-leader evt_3qjemqd1sqkb9). Under the Steward's pre-decision evt_1381jqhdqyzt7 the bracket worker route splits out of CAPACITY, which closes on 7b-7d with AC-1 narrowed for the three rows. Steward-framed 2026-12-16."
---

# Route a worker-entered K through the bracket settlement

## Objective

bracket_rows, line_service and supervisor pass the bracket settlement and
reach `close`. line_service and supervisor then run natively with output
equal to the interpreter's. This carries CAPACITY's close pass (supervisor
9 keys, line_service 22) and native parity.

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

## Order of work

1. **D0 (log-only, one run of the three rows at the CAPACITY landing).**
   For each of the 21 regions, log the chain from the settlement's merge
   to the resume across each function return it crosses, and what a
   worker-entered K would have to return through. The Architect rules the
   route on the return; no production edit before the ruling.
2. Implement the ruled route, one region instance per placement M2 lists.
3. The close pass and native parity carried from CAPACITY.

## Acceptance

- **AC-1.** bracket_rows, line_service and supervisor pass brackets.rs:478
  and bracket_emission.rs:152 and reach `close`. line_service and
  supervisor run natively, with output equal to the interpreter's.
- **AC-2.** The mutation that drops the Worker entry reproduces the
  bracket_emission.rs:152 refusal on bracket_rows. The mutation that places
  one region at `k_emission_placement` only reproduces the brackets.rs:478
  refusal on line_service.
- **AC-3.** The C4 durable row from CAPACITY item B stays green on both
  arms. Every new test file has its `scripts/ci-read-sets.tsv` row, and
  CI is green.

## Stop conditions

- D0 shows that a worker-entered K cannot reach the resume without a new
  continuation kind: stop to the Architect.
- A new first refusal after the bracket settlement: a hard stop, counted
  on this WP's own §1a.
- Any change to 7d's census, agreement check, pin or the core.rs backstop:
  stop to the Architect.

## Hard-stop inventory

§1a count 0.
