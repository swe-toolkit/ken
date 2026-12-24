---
id: RT-NATIVE-SECOND-NONBLOCKING-ACCEPT-TRAPS
title: "Two non-blocking accepts one after another build natively without a diagnostic and then stop with 'malformed borrowed process input'. ken run answers. Repair the second accept"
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

# A second non-blocking accept

## Objective

A native program that calls `with_socket_accept_nonblocking` twice in a row gives
the same answer as in `ken run`.

## Fixed inputs

Programs: `/workspaces/ken/tmp/stw-accept2/`. `Y2` calls it twice on one listener
with no peer, then writes `end`. `Y1`, the control, calls it once.

| Program | `ken run` | native |
|---|---|---|
| `Y1` | `end`, exit 0 | `end`, exit 0 |
| `Y2` | `end`, exit 0 | exit 1, `ken native trap: malformed borrowed process input` |

- The table was measured with a compiler of an older main. The Architect saw the
  same trap on `a60f9acdf` and on TRAP's candidate `cdec26f70`, so neither
  package repairs it.
- The build gives no diagnostic.
- `main` never reads its `ProcessInput`. The message may name the wrong thing.
- **The cause is not known.** Whether two accepts that both find a peer, or a
  blocking accept before a non-blocking one, fail too has not been measured.
- `supervisor` and `line_service` accept in a recursive loop and run natively.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Name the operand that arrives malformed and
  where it is made. Measure the two open cases above. The Architect rules.
- **AC-1.** `Y2` gives `end` and exit 0 in both lanes. Rows cover a peer at the
  first accept only, at the second only, and at both.
- **AC-2.** Three accepts in a row agree as well.
- **AC-3.** Undoing the repair makes a `Y2` row fail with the trap. CI is green.

## Stop

- The repair would only turn the trap into a refusal: report it first.

Checks: 4 fired: both programs were run in both lanes. 8 fired: `Y1` differs from
`Y2` in the second accept only.
