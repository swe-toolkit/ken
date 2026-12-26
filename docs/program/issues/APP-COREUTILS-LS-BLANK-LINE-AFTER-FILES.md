---
id: APP-COREUTILS-LS-BLANK-LINE-AFTER-FILES
title: "ls leaves out the blank line after the file names when none of the directories can be opened"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_5cswh2hn3chht. Older than the landing it hunted. Steward-framed 2026-12-26."
---

# The blank line belongs to the file names

## Objective

`ls f shut`, where `shut` is a directory that may not be read, writes the
octets that GNU writes.

## Fixed inputs (GNU 9.7, `LC_ALL=C`, output to a pipe, not root)

| Operands | GNU's output | Ken's output |
|---|---|---|
| `f shut` and `shut f` | `f`, a blank line | `f` |
| `f shut shut2` | `f`, one blank line | `f` |
| `f shut dir` | `f`, a blank line, the section of `dir` | the same |
| `shut dir`, `dir shut` | the section of `dir`, no blank line | the same |
| `shut shut2`, `nope shut` | nothing | nothing |
| `f nope` | `f`, no blank line | the same |

- **The rule that fits every row:** the blank line follows the file names when
  at least one operand is a directory, whether or not it can be opened. Between
  two sections it belongs to the later one, and one that cannot be listed has
  none.
- **Where:** the `Unlisted` arm of `list_sections`, `examples/ls/ls.ken.md`. It
  leaves the line to the next section that can be listed.
- `cat_coreutils_ls.rs` has a row with a file, a directory and one that may not
  be read. It passes, because the readable directory brings the line.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Every operand list of the table is compared with GNU `ls`: output,
  message and exit code. `f shut` and `f shut shut2` are red without the
  change.
- **AC-2.** The sentence in the tool's text on a directory that cannot be listed
  says what happens to the blank line. CI is green.

## Stop

- An operand list outside the table differs from GNU after the change. Report
  it.

Checks: 7 fired: GNU was run on ten operand lists. 3 fired: searched the issue
files; no open one names this line.
