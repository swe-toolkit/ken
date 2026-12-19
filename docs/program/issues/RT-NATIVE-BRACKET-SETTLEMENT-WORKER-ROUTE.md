---
id: RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE
title: "Under the 7d census bracket_rows and one_specialization enter K as a worker, and the bracket settlement has no Worker entry. Transfer K through the row's own context so that one S has exactly one K entry, and move the rows to the checked-IH frontier"
status: ready
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY]
blocks: [RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE, RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY]
github: null
origin: "CAPACITY 7e D0 returned arm E2 (Architect evt_2jvpf0acxg0pw on runtime-leader evt_3qjemqd1sqkb9). Under the Steward's pre-decision evt_1381jqhdqyzt7 the bracket worker route splits out of CAPACITY, which closes on 7b-7d with AC-1 narrowed for the three rows. Steward-framed 2026-12-16. Narrowed 2026-12-17 to the single-K-entry rule for bracket_rows and one_specialization; line_service and supervisor move to RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY (Architect evt_1rak68dtttdkf). Edit ruled 2026-12-17 (direction T, Architect evt_730zj5tw27tme); close moves to RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE."
---

# Route a worker-entered K through the bracket settlement

## Objective

bracket_rows and one_specialization pass the bracket settlement with
exactly one K entry for each S, transferred through the row's own context.
They then refuse at the next frontier, the checked-IH capture invariant
(aggregates.rs:5448); reaching `close` moves to
RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE. line_service and
supervisor are out of scope: they keep their current brackets.rs:478 pins,
and their close pass and native parity move to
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
  eliminator. This is neither pre-ruled branch X nor Y.
- **The ruling (Architect `evt_730zj5tw27tme`, direction T).** Y is
  withdrawn. The four CC(2) calls fold K's result after B returns; they
  are not a second entry. All three regions are Deferred roots with a
  ClosureArgument K placement, and each row already names the CS's own
  context as K's identity (CC1, CC2 under CA0; CC3 under CA1). Only two
  Predeclared-only guards keep them off `transfer_bracket_k` and
  `verify_recorded_k_transfer_discharges`. The ruled diff is the 3-file
  diff (+43/-14) in that event, probe-verified at `ca9f06468`:
  - calls.rs:1521 admits a ClosureArgument placement for a K transfer;
  - core.rs:7969 and :18591 try `transfer_bracket_k` before the Worker
    entry;
  - brackets.rs:323 selects a ClosureArgument K's context by the row's
    identity; the Predeclared arm keeps uniqueness by body and the
    template-only check.

  The probe measured all three regions transferring, one recorded
  discharge per emission instance, and B's raw-worker entry unreached.

## Order of work

1. D0, M1 and M2 are done (log-only).
2. Apply the ruled diff from `evt_730zj5tw27tme` exactly, and no other
   production change.

## Acceptance

- **AC-1.** The shared frontier assertion (test.rs:458 and :1108) is
  re-pinned to the checked-IH string: "a checked-IH capture child carries
  no source occurrence, so there is nothing to reconcile the emitter's
  operand against". Four rows assert it:
  bracket_rows_are_issued_once_per_closure_argument_specialization,
  one_specialization_bracket_moves_past_worker_disposition,
  response_rows_are_issued_once_per_closure_argument_specialization and
  aggregate_ownership_meet_guard_folds_agreeing_owners_under_one_root.
  The other six rows in the file stay green, including line_service and
  supervisor at brackets.rs:478. A log-only receipt shows one recorded
  discharge per emission instance.
- **AC-2.** Each mutation reddens the four rows:
  - Worker-before-transfer restored at core.rs:7969 and :18591 gives "a
    worker-entered response K reached a bracket settlement planned for its
    body layout".
  - The ClosureArgument arm dropped at calls.rs:1521 gives "a bracket K
    transfer has no predeclared S placement".

  QA confirms that no other `transfer_bracket_k` consumer changes route;
  the ring runs that consumer check.
- **AC-3.** The C4 durable row from CAPACITY item B stays green on both
  arms. Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row, and
  CI is green.

## Stop conditions

- D0 shows that a worker-entered K cannot reach the resume without a new
  continuation kind: stop to the Architect.
- A first refusal on any of the four rows other than the checked-IH
  string: a hard stop, counted on this WP's own §1a. The checked-IH
  frontier itself is the follow-on's, not a stop here.
- The ruled edit moves line_service's or supervisor's first refusal off
  brackets.rs:478: report it; that row is the follow-on's.
- Any change to 7d's census, agreement check, pin or the core.rs backstop:
  stop to the Architect.

## Hard-stop inventory

§1a count 1 (`evt_1cqc39z1rkpb6`). Inventory entries are on
`thr_4vzj1t7dy9ws1`.
