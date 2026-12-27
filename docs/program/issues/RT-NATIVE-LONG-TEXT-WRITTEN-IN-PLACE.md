---
id: RT-NATIVE-LONG-TEXT-WRITTEN-IN-PLACE
title: "The native compiler writes a constant text out octet by octet where a match joins its arms or a program turns it into a list: up to 54,000 instructions for one text"
status: ready
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-PURE-FUNCTION-COMPILED-AT-EVERY-CALL]
blocks: []
github: null
origin: "research evt_1zak9txpd8bap. Steward-framed 2026-12-26."
---

# A constant text is data, not code

## Objective

The code for a constant text has the same size whatever the length of the text.

## Fixed inputs

Measured on `4a15811cf`; files in `/workspaces/ken/tmp/research-size.GXSG/`.

- **In a join:** the small program `p/a3.ken` with texts of 1, 50, 200 and 400
  octets has 41,785, 54,133, 91,933 and 142,333 instructions in its largest
  function. In the first compile attempt it has 39,591 for all four. The second
  attempt builds the text in place; which refused join causes that attempt is not
  measured.
- **In `bytes_to_list`:** when the text is known at compile time the list is written
  out node by node. In `mv` that is up to 54,000 instructions for one use, and
  1,596,395 for three places in one function.
- `RT-NATIVE-BYTES-TO-LIST` (merged) has the run-time loop for a text that is not
  known.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0.** Name the join that is refused and causes the second attempt, and take
  the repair of each of the two places to the Architect.
- **AC-1.** `a3` with the four lengths: the largest function differs by less than
  1,000 instructions. A row compares them.
- **AC-2.** `bytes_to_list` of a constant of 1, 50 and 400 octets: the same, and the
  list equals `ken run`'s. A constant of no octets gives the empty list.
- **AC-3.** A program that needs the list at compile time still builds.
- **AC-4.** Each repair undone turns its row red. CI is green.

## Stop

- The list of a constant is part of a static plan that cannot be read back from
  data.

Checks: 8 fired: four lengths are compared, because one total would fall for other
reasons too.
