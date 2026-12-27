---
id: RT-NATIVE-LONG-TEXT-WRITTEN-IN-PLACE
title: "The native compiler writes a constant text out octet by octet where a match joins its arms or a program turns it into a list: up to 54,000 instructions for one text"
status: merged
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

Merged as `592dee0eebf2130cd2adeb1349afa8060afddc40` (PR #6511).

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

- **Six places have the one cause** (`evt_6ram52xnzwmpx`), and all six are in scope:
  the two above, `bytes_concat`, `string_to_list_char` and two more in that table. A
  list written out in the source, a big `Int` and a byte pattern are not.
- **The form is ruled** (Architect, `evt_5ft3znwvywncq`): one read-only data object
  for the constant texts of a program.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0.** Name the join that is refused and causes the second attempt, and take
  the repair of each of the two places to the Architect.
- **AC-1.** For each of the six places, a small program with a text of 1, 50 and 400
  octets: the number of instructions of the whole program differs by less than 100.
  For the join, the largest function of `join` as well. Each of the six is red on the
  unrepaired base. (The first measure passed without a repair after
  `RT-NATIVE-PURE-FUNCTION-COMPILED-AT-EVERY-CALL`.)
- **AC-2.** At each of the six places the program equals `ken run` for a text of 0, 1
  and 400 octets.
- **AC-2b.** The same text at two places in one program is in the data once, and a
  text that is the end or the middle of another is still read right.
- **AC-3.** A program that needs the list at compile time still builds.
- **AC-4.** The repair of one place undone turns that place's row red, and only that
  one. Every example that builds keeps its verdict, and none takes a tenth longer to
  build. CI is green.

## Stop

- The list of a constant is part of a static plan that cannot be read back from
  data.

Checks: 8 fired: four lengths are compared, because one total would fall for other
reasons too.
