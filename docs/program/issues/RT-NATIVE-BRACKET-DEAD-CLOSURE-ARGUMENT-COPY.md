---
id: RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY
title: "line_service and supervisor refuse while lowering closure-argument worker instances: the dead set is per capturing worker, not per body. Drop a worker's function from the executable units only when nothing installs it callably and no value enters it, so that both rows reach close and run natively"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect ruling evt_1rak68dtttdkf item 1 on the WORKER-ROUTE M1 return evt_5z0paefk5t1sb: Steward residual, a follow-on candidate. Steward-framed 2026-12-17. Recut 2026-12-20 to per-worker executability: Architect evt_3vyv82gq35w69 branch 2, selected by M2 evt_4f7ezrbxggc36."
---

# Per-worker executability for closure-argument workers

## Objective

line_service and supervisor pass brackets.rs:478, reach `close`, and run
natively with output equal to the interpreter's. This carries CAPACITY's
close pass (supervisor 9 keys, line_service 22) and native parity, which
WORKER-ROUTE no longer delivers.

## Settled inputs (M1, WIP `ca9f06468`, Architect `evt_1rak68dtttdkf`)

- **line_service, measured.** F82 has exactly one planner StaticBody edge,
  F69@4001. The code emitted at 4001 calls `Context(CC(4))` through
  `call_declared_context` (calls.rs:1293). No emitted call in any lowered
  function targets `Unit(F82)`, and CS(2)'s own function also calls CC(4)
  at 4001. The raw CA(13)/F82 lowering is a copy with no emitted caller,
  and brackets.rs:478 ("a marked bracket settlement is lowered outside its
  K call's emission placement") fires on that copy.
- **supervisor, not measured dead.** F83 refused before reaching its 3237
  site, and the CA chain F69@3503 -> F89 -> F87 -> F85 -> F83 -> F82 was
  never emitted. Its first refusal is the same :478 in F82.
- **Inferred only, not measured:** the two direct calls at
  aggregates.rs:7618 and :7874 that no planner edge hooks, and the
  CC(4)/funcid211 pairing.

## Recut (M2, WIP `74f3c1e13`, Architect `evt_3vyv82gq35w69`)

- **The body-keyed cut is wrong.** The refined (iv) at `74f3c1e13`
  superseded a worker entry that has an emitted caller. A worker W is
  entered through `capturing_worker_calls[W]` at calls.rs:2237 (receiver
  value) and core.rs:7078 (response K), and neither has a template
  alternative, so installer coverage cannot supersede them. **`74f3c1e13`
  must not land.**
- **M2 measured** (`evt_4f7ezrbxggc36`). At the first core.rs:7114 miss, W
  is a sibling, not the refusing worker, in both rows. In line_service,
  instance CA(13)/F82 under CS(2) has a K at 3971 entering CA(12)/F81 (body
  3955). In supervisor, instance CA(102)/F170 under CS(33) has a K at 3211
  entering CA(101)/F169 (body 3179). Both refuse N0003, "a handler-owned
  response K's worker has no declared target in this function". Later
  misses are unmeasured.
- **So the dead set is per worker.** `body_dispositions` is keyed by body
  and cannot express it. The edit moves to per-worker executability: drop
  Fw from `executable_units` only when W has no installer that installs it
  callably and no value route. Five routes reach Fw: units.rs:1925 install,
  calls.rs:2237 value call, core.rs:7078 response K, units.rs:397 planning
  edge retarget, calls.rs:1209 carried invocation.
- A scope-level `capturing_worker_of` construction test is vacuous: it holds
  for every W (closure_arguments.rs:454, :1073).

## Order of work

1. **AC-0.** The Architect rules the per-worker executability predicate
   from M2's data, naming each of the five routes it reads. No production
   edit before the ruling.
2. Implement it from current `origin/main`, not on `74f3c1e13`. Parts of
   that WIP may be reused. Then do the close pass and native parity.

## Acceptance

- **AC-1 (amended, Steward `evt_7xj9j5ejt5a5q` on Architect
  `evt_1cvh5z46h86vk`).** line_service and supervisor (i) pass
  brackets.rs:478; (ii) their first refusal is exactly N0004 (line_service:
  ungrounded result word of a non-staged capturing-worker callee) or N0003
  (supervisor: two Deferred response rows at one source Vis), as
  characterised in that ruling; (iii) S1-S5 clean. Reaching `close` and
  native parity move to the two follow-ons
  `RT-NATIVE-STAGED-RESULT-NON-STAGED-WORKER-REALIZATION` and
  `RT-PLANNER-DUPLICATE-DEFERRED-RESPONSE-AT-VIS`. Rustfmt only on lines this
  WP adds or changes.
- **AC-2.** Keying the disposition by body again reproduces a refusal on
  line_service (brackets.rs:478 or the N0003 response-K miss). Dropping a
  worker that a value route enters fails by name. bracket_rows and
  one_specialization stay green.
- **AC-3.** Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row,
  and CI is green.

## Stop conditions

- The edit would skip a function that some emitted call targets: stop to
  the Architect.
- A first refusal after brackets.rs:478 other than N0004 or N0003 as
  characterised: a hard stop, counted on this WP's own §1a.

## Hard-stop inventory

§1a count 2.

1. a capturing worker entered through a closure value (response K) was
   superseded -- keyed on installer coverage, which governs body-keyed
   dispatch only (Architect ruling `evt_3vyv82gq35w69`).
2. a capturing worker counted entered at a construction site that lowering
   binds as a compile-time StaticWorker (no Fw reference; its call routes
   through the calling Function's body-keyed tables) -- keyed on
   capturing_worker_of, the planner's naming of a literal's worker, not on a
   call lowering emits (Architect ruling `evt_agaeeye4mgk3`).
