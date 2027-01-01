---
id: CAT-SYSTEM-IO-FOLD-FILE-ON-THE-OPERAND-PARTS
title: "foldFile opens, reads and closes a file with code of its own, beside the package that does the same for every operand"
status: ready
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [CAT-SYSTEM-IO-OPERAND-SOURCE]
blocks: []
github: null
origin: "Architect evt_4kqwscm142dc7, 2027-01-01, in the ruling on CAT-SYSTEM-IO-OPERAND-SOURCE. Steward-framed the same day. L3."
---

# One loop that reads a file

## Objective

The catalog holds one opening, one buffer and one loop that read a file to its
end. `foldFile` keeps its name, its type and its answers, and stands on them.

## Fixed inputs

- **`foldFile` and its two private procedures** open, read and close by
  themselves. `Capability.System.Operand` has the parts: `withOperand`, `feed`
  and the bound.
- **The difference that stays:** the step of `foldFile` is pure, and `-` is the
  name of a file there.
- **The law on the cut of the input** is public in
  `Data.Collections.StepThrough`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The two private procedures are gone. Every test and every example
  that uses `foldFile` stays as it is, with the same errors for a file that
  cannot be opened, read or closed.
- **AC-2.** Every user of `foldFile` that builds natively today still does, and
  its time and native size stay within 5 percent.
- **Mutation.** A step that misses the last piece turns a row of `foldFile`
  red. CI is green.

## Stop

- A user of `foldFile` stops building natively, or an answer changes.

Checks: 3 fired: by the Architect's reading of the page; the users are listed
in AC-1 by rule and not by name.
