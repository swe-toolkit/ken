---
id: APP-COREUTILS-REALPATH-DOT-AFTER-A-MISSING-NAME
title: "realpath -s refuses missing/./x, which GNU prints as missing/x"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-REALPATH]
blocks: []
github: null
origin: "Adversary evt_2817d04gqgw70, finding 2 (hunt of UNION-30). Steward measured GNU 9.7 and framed 2026-12-28. L3b."
---

# A dot is only a question if nothing follows it

## Objective

`realpath -s` accepts and refuses the paths with `.` that GNU accepts and refuses.

## Fixed inputs

- **GNU 9.7, with `-s`,** where `missing` does not exist, `dang` is a link to
  nowhere and `file` is a file:

| Path | GNU |
|---|---|
| `missing/./x`, `missing/././x`, `missing/.//x`, `missing//./x` | `missing/x`, exit 0 |
| `missing/./x/./y`, `missing/x/./y`, `d/./missing/./x` | printed without the dots, exit 0 |
| `dang/./x` | `dang/x`, exit 0 |
| `missing/.`, `missing/./.`, `missing/.//`, `dang/.` | No such file or directory |
| `missing/./..`, `missing/.//..`, `missing/./x/.`, `missing/./x/..` | No such file or directory |
| `file/.`, `file/./x` | Not a directory |

- **The rule that fits all of them:** after a missing name, a run of `.` and `/` is
  an error only if no ordinary name follows it.
- **The cause:** `stroll` tests the name before every `.`
  (`Capability.Filesystem.Path.Resolve`), and the text above it states that rule.
- The same path as an operand of `--relative-to` is refused too.
- Without `-s`, and with `-m`, the tool agrees with GNU.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** A row for each path of the table, with `-s`, and one with
  `--relative-to=missing/./x`. The text on the page states the new rule.
- **AC-2.** The rows without `-s`, with `-e` and with `-m` do not change. If
  `readlink` shares this code when the package starts, its rows are run too.
- **Mutation.** The rule of today: `missing/./x` turns red. A rule that never tests
  before `.`: `missing/.` turns red. CI is green.

Checks: 6 fired: the Adversary's 2,150 random commands gave 29 differences, all of
this kind.
