---
id: RT-NATIVE-A-TABLE-IS-COMPILED-WHERE-IT-IS-USED
title: "A constant table is compiled again at each place that uses it, so each use of a table of options adds its whole size"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-PROOF-NAMES-A-RESULT-GROWS-THE-BUILD]
blocks: []
github: null
origin: "ergo-implementer evt_104wnyy4j86ts, 2027-01-02: du grew by 98 percent with its table of options. Measured and Steward-framed the same day."
---

# A constant is compiled once

## Objective

A constant that is data is compiled once. Each further use costs about a call.

## Fixed inputs

- **Measured** with the compiler of UNION-97, in octets of the program. `table` is a
  constant list of records; each of `k` functions searches it once. All programs
  equal `ken run`.

| Rows | one use | two uses | the second use adds |
|---|---|---|---|
| 1 | 828,528 | 857,200 | 28,672 |
| 10 | 939,120 | 1,082,480 | 143,360 |
| 20 | 1,066,096 | 1,336,432 | 270,336 |
| 40 | 1,320,048 | 1,844,336 | 524,288 |

- **Programs:** `/workspaces/ken/tmp/stw-table.HCKr/`; `g.py ROWS USES` writes one.
- **In `du`** the table of 29 refused options accounts for 1.2 of 6.1 million octets
  and seems to stand in two functions. Each of the 46 coreutils gets such a table.
- **The table's octets are built again at each use** when the program runs, too.
- **Functions are kept** and called if they are large enough
  (`omega_erasure/kept_functions.rs`). That constants never are is read from the
  sizes above, not from the code.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, before code.** The place where a constant is written out, and the rule for
  which constants stay there, go to the Architect. A `match` on a constant that is
  decided while the program is built must stay decided.
- **AC-1.** With 40 rows the second and the third use add at most 50,000 octets each.
  One use is no larger than today by more than 2 percent.
- **AC-2.** `examples/du` and `examples/ln`: size before and after in the handoff,
  and the same answers as `ken run` in their native rows.
- **AC-3.** A constant that holds a function, and one whose computing stops with a
  fault, keep their answers. A constant that no run uses is not computed.
- **No program that builds today is refused.** CI is green.

## Stop

- The repair needs static data in the program file, which is another design: report
  what it would save.

Checks: 4 fired: ten programs built and run here. 6 fired: one kind of table, lists
of records with numbers and octets. 9 fired: rows and uses varied apart.
