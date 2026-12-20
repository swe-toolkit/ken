---
id: RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY
title: "A raw closure-argument function whose only planner StaticBody edge is emitted as a context call is still lowered, and a bracket S inside it refuses at brackets.rs:478. Stop lowering the copy with no emitted caller, so that line_service and supervisor reach close and run natively"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect ruling evt_1rak68dtttdkf item 1 on the WORKER-ROUTE M1 return evt_5z0paefk5t1sb: Steward residual, a follow-on candidate. Steward-framed 2026-12-17."
---

# Do not lower a closure-argument copy that has no emitted caller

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

## Order of work

1. **M0 (log-only, one `scripts/ken-cargo` run of the two rows, hooks
   restored byte-for-byte).** Measure the supervisor chain's emitted
   callers, every call the two aggregates.rs sites emit and its target,
   and the CC(4)/funcid211 pairing. Then report it to the Architect, who
   rules the edit. No production edit before the ruling.
2. Implement the ruled edit, then the close pass and native parity.

## Acceptance

- **AC-1.** line_service and supervisor pass brackets.rs:478 and reach
  `close` (supervisor 9 keys, line_service 22), and run natively with
  output equal to the interpreter's.
- **AC-2.** The mutation that lowers the raw copy again reproduces the
  brackets.rs:478 refusal on line_service. bracket_rows and
  one_specialization stay green.
- **AC-3.** Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row,
  and CI is green.

## Stop conditions

- M0 shows that the supervisor copy has an emitted caller: report it as
  found. That row is not a dead copy, and the Architect rules it.
- The edit would skip a function that some emitted call targets: stop to
  the Architect.
- A new first refusal after brackets.rs:478: a hard stop, counted on this
  WP's own §1a.

## Hard-stop inventory

§1a count 1.

1. a capturing worker entered through a closure value (response K) was
   superseded -- keyed on installer coverage, which governs body-keyed
   dispatch only (Architect ruling `evt_3vyv82gq35w69`).
