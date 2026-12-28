---
id: APP-COREUTILS-SORT-OLD-FORMS
title: "sort refuses three old forms that GNU sort 9.7 accepts, and quotes a name in three messages by the wrong rule"
status: active
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-SORT-DROP-IN]
blocks: []
github: null
origin: "Adversary evt_5byf05z082zwh (hunt of UNION-40); GNU 9.7 measured again by the Steward 2026-12-28. Parity of sort (operator 2026-12-22). L3b."
---

# The last old forms of sort

## Objective

`examples/sort/sort.ken.md` gives GNU's answer for the commands below, so that its
sentence "These are all the options of GNU `sort`" is true.

## Fixed inputs (GNU 9.7, `LC_ALL=C`; `a` holds `b`, `a`)

| Command | GNU's exit | GNU's answer |
|---|---|---|
| `POSIXLY_CORRECT=1 sort a -o out` | 0 | writes `out` |
| the same with `--` before `a`, with `_POSIX2_VERSION=200112`, or with nothing after `-o` | 2 | `sort: cannot read: -o: No such file or directory` |
| `POSIXLY_CORRECT=1 sort -c a -o out` | 2 | `sort: extra operand '-o' not allowed with -c` |
| `_POSIX2_VERSION=200112 sort +1 -2 b` | 0 | sorted by that key; so is a lone `+1` after such a pair |
| the same with `POSIXLY_CORRECT=1` | 2 | `sort: cannot read: +1: No such file or directory` |
| `sort -y a`, `sort -y 100 a`, `sort -y100 a` | 0 | sorted; `-y` and its number do nothing |
| `sort a -y` | 2 | `sort: option requires an argument -- 'y'` and the hint |
| `sort -c "it's"` | 1 | `sort: it's:2: disorder: a`: the name as it is |
| `sort -c a "it's"` | 2 | `sort: extra operand "it's" not allowed with -c` |
| `sort -c a 'x\y'` | 2 | `sort: extra operand 'x\y' not allowed with -c` |

- **More rows and Ken's present answers:** `run.sh` and `u40.txt` in
  `/workspaces/ken/tmp/adversary-scratch/sort-options-after-an-operand/`. Eleven of
  its commands agree today and must stay as they are.
- **The quoting exists:** `shell_escape_always_bytes` in `Data.Text.ShellEscape`.
- `sort -y` was tried with a number only. Try other arguments beside GNU before the
  code.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Each row of the table, and each command of `run.sh`, matches GNU's exit,
  stdout, stderr and files in `ken run`. Expected answers are recorded constants.
- **AC-2.** The page describes `-y` and what an operand ends under
  `POSIXLY_CORRECT`. Both sentences about the two names in the environment are true.
- **AC-3.** The other messages that name an operand are held against GNU with the
  names `it's` and `x\y`, and the handoff lists them.
- **Mutations,** each red on a named row: `-o` after an operand is a file again; a
  lone `+N` with version 200112 becomes a key. CI is green.

## Stop

- None expected.

Checks: 7 fired: every row of the table was run on GNU 9.7 by the Steward.
