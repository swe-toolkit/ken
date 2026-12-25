---
id: RT-NATIVE-SECOND-NONBLOCKING-ACCEPT-TRAPS
title: "Two socket brackets one after another inside a listener's body build natively without a diagnostic and then stop. ken run answers. The planner's list of returned effects omits what the enclosing bind returns"
status: ready
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-BODY-INPUT-MATCH-TRAP]
blocks: []
github: null
origin: "Architect evt_42vm5wv1stdhx section 4, found while ruling RT-NATIVE-BRACKETS-IN-SEQUENCE-GROWTH. Reproduced by the Steward 2026-12-24."
---

# Two socket brackets in a row inside a listener's body

## Objective

A native program that opens two socket resources in a row inside a listener's body
gives the same answer as in `ken run`.

## Fixed inputs

Programs: `/workspaces/ken/tmp/stw-accept2/` and `tmp/accept2/`. `Y2` calls
`with_socket_accept_nonblocking` twice on one listener
with no peer, then writes `end`. `Y1`, the control, calls it once.

| Program | `ken run` | native |
|---|---|---|
| `Y1` | `end`, exit 0 | `end`, exit 0 |
| `Y2` | `end`, exit 0 | exit 1, `ken native trap: malformed borrowed process input` |

- **Not only accepts** (AC-0, `evt_201em04g9d81d`): two blocking accepts, two
  connections and two plain listeners trap too. Directly in `main`, two in a row
  work. The build gives no diagnostic, and no program gave a wrong answer.
- **The cause.** The operand that arrives malformed is a pending effect's member
  number, not process input. `returned_vis_in_context`
  (`planning/static_transition/returned_vis.rs`) stops at the second bracket's own
  bind. It leaves out what the enclosing bind, the listener's, returns after it.
- That predicts all 30 programs measured: 20 trap and 10 answer.
- `supervisor` and `line_service` accept in a recursive loop and run natively.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect).** Ruled (`evt_731jc3mt4h790`): the walk follows the call that
  takes the context's own result, the member stays in the list, and no guard is
  added at build time. The reference is `c3fb78ba6`. Some programs grow;
  `RT-NATIVE-RELAY-COPIES-CARRY-EVERY-ARM` repairs that.
- **AC-1.** `Y2` gives `end` and exit 0 in both lanes. Rows cover a peer at the
  first accept only, at the second only, and at both, and two connections and two
  listeners in a row.
- **AC-2.** Three accepts in a row, and two file or buffer brackets in a row inside
  a listener's body, agree as well.
- **AC-3.** Undoing the repair makes a `Y2` row fail with the trap. CI is green.

## Stop

- The repair would only turn the trap into a refusal: report it first.

Checks: 4 fired: both programs were run in both lanes. 8 fired: `Y1` differs from
`Y2` in the second accept only.
