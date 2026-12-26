---
id: RT-INTERP-CONSTANT-EVALUATED-ONCE
title: "ken run evaluates a constant's body again at every use, so a tool that names a large bound pays for it each time: du spends about 1.8 s on every directory. Evaluate it once and keep the value"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "ergo-implementer evt_3h5c1wzmm1j89, found while building APP-COREUTILS-RM. Steward-framed 2026-12-24 and measured the same day."
---

# A constant is evaluated once

## Objective

In `ken run`, a top-level constant that takes no argument is evaluated at its
first use. Later uses get the same value at no further cost.

## Fixed inputs

- A constant of 65,536 as a `Nat`, `mul (mul four four) (mul sixty_four
  sixty_four)`. CPU seconds in a debug build, on an earlier main:

| uses | the constant named each time | its value passed as a parameter |
|---|---|---|
| 0 | 1.9 | |
| 1 | 3.4 | 3.3 |
| 5 | 9.6 | 3.3 |
| 10 | 17.1 | 3.4 |

- Both forms of the program with five uses give the same exit status.
- `examples/du/du.ken.md` names `batch_bound` for each directory it reads. Ten
  nested directories cost 18 s more CPU than an empty run. `rm` had the same
  fault and now passes the value down: 1.75 s to 0.25 s per directory.
- Computed constants are common: `ls`, `cat`, `sort`, `tee`, `wc`, and
  `Protocol.Http1.Message`, which defines about 40 from one another.
- **Rule today:** `spec/40-runtime/42-evaluation.md`, δ: a constant unfolds to
  its body, evaluated in the empty environment.
- Programs: `/workspaces/ken/tmp/stw-const.xz95/` (`c1`, `c5`, `c10`, and `p1`,
  `p5`, `p10`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- The interpreter keeps the finished value of a constant and gives it to later
  uses. A constant that is never used is never evaluated.
- Only a finished value is kept. A constant that faults, or gives `unknown`, does
  the same thing at each use as it does today.
- One sentence in the δ rule of spec 42, if the Architect wants it stated.

Out: the native build, the kernel, and rewriting `du` or `ls`.

## Acceptance

- **AC-0 (Architect), before code.** Where the value is kept, how long it lives,
  and whether a constant with level arguments has one value or several.
- **AC-1.** Ten uses do the work of one, counted in evaluation steps and not in
  seconds. Mutation: do not keep the value; the row reddens.
- **AC-2.** An unused constant whose body faults does not fault the program. A
  used one faults as today. Both have rows.
- **AC-3.** `du` on ten nested directories does the bound's work once, with the
  same output as before. CI is green.

## Stop

- A kept value can be freed or changed while a later use still needs it.

Checks: 4 fired: `du` names the constant inside the loop's caller, read in its
source. 8 fired: seconds depend on the machine, so AC-1 counts steps. 9 fired:
the two forms differ only in where the constant is named.
