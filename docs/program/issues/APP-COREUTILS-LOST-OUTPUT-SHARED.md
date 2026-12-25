---
id: APP-COREUTILS-LOST-OUTPUT-SHARED
title: "mv -v gives a reason for a lost line where GNU gives none. mkdir and rm each carry the same record of lost output that gets it right: share one, and use it in mv"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-RM, APP-COREUTILS-WC-MV-FAILURE-PATHS]
blocks: []
github: null
origin: "ergo-implementer evt_3zy0whssvhsmb, measured while repairing mkdir. Operator 2026-07-11: a repeated idiom should be supported. Steward-framed 2026-12-24."
---

# One record of lost output

## Objective

`mv -v` ends as GNU does when its lines cannot be written, and `mkdir`, `rm` and
`mv` share one catalog definition of the rule.

## Fixed inputs

- **The rule (GNU 9.7).** A tool that lost lines of standard output ends with
  `TOOL: write error: REASON` and exit 1. If a message on standard error follows
  the last lost line, the reason is left out: `TOOL: write error`.
- Measured into `/dev/full`, with `a` and `b` present and `no` missing:

| Command | GNU | `mv` today |
|---|---|---|
| `mv -v a no d` | `mv: write error` | `mv: write error: No space left on device` |
| `mv -v no a d` | with the reason | the same |
| `mv -v a no b d` | with the reason | the same |

- The files move alike in all three.
- `examples/mkdir` (`5a45150ea`) and `examples/rm` (`f0b9971b2`) each define
  `data Output = AllWritten | Held IOError | Dropped` and the steps on it.
- Other tools also write `write error`. Whether a message can follow a lost line
  in them has not been checked.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- The type and its two steps, a line was lost and a message was written, in the
  catalog module that already holds the tools' error text. The step functions
  have their laws proved: a message after a lost line drops the reason, and a
  later lost line brings one back.
- `mkdir`, `rm` and `mv` use it, and the two private copies go.

## Acceptance

- **AC-1.** The three `mv` commands above are rows and match GNU.
- **AC-2.** The existing rows of `mkdir` and `rm` pass unchanged. Mutations:
  always keep the reason, and always drop it; each reddens a row of `mv`.
- **AC-3.** Name every other tool in `examples/` that can write to standard error
  after a lost line, from its source, and measure those against GNU. Repair a
  tool that differs in the same way; report any other difference. CI is green.

## Stop

- The shared form would make a tool keep all its output until the end.

Checks: 7 fired: `mv`, the sibling of the repaired `mkdir`, was run on three
orders and fails on one. 8 fired: two of the three orders agree with GNU already,
so only the first separates the forms.
