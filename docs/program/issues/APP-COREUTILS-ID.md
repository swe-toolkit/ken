---
id: APP-COREUTILS-ID
title: "Add id: say which user a process runs as, and which groups a user has"
status: active
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [RT-HOST-ACCOUNT-NAMES]
blocks: [APP-COREUTILS-WHOAMI-GROUPS]
github: null
origin: "Operator 2026-12-18: coreutils cycle, process slot. Steward measured GNU id 9.7 here, LC_ALL=C, 2026-12-29. Steward-framed 2026-12-29."
---

# id

## Objective

A new literate tool, `examples/id/id.ken.md`, that prints user and group identities
as GNU `id` does.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

All measured cases are in `/workspaces/ken/tmp/stw-id-gnu.gxZt/table.txt` (command,
exit, output, stderr; `@` stands for a zero octet and `~` for a line end). The ones
that shape the tool:

`id [-agGnruz] [USER]...` with the long names of these options, in any order.

| command | result |
|---|---|
| `id` | `uid=1000(node) gid=1000(node) groups=1000(node),994(rustlang),...` |
| `id`, a number without a name | the number without brackets, exit 0 |
| `id` where the effective number differs | `euid=` and `egid=` parts after `gid=` (POSIX; not measured) |
| `id -u`, `-g`, `-G`; `-n`, `-r` with them | one line; the groups separated by a space |
| `id -un`, no such name | `id: cannot find name for user ID 4321`, prints `4321`, exit 1 |
| `id -n`, `-r`, `-nr` | `id: printing only names or real IDs requires -u, -g, or -G` |
| `id -ug` | `id: cannot print "only" of more than one choice` |
| `id -z` | `id: option --zero not permitted in default format` |
| `id -zG root node` | a zero after each group, one more after each user |
| `id root nosuch node` | the two that exist, `id: 'nosuch': no such user`, exit 1 |
| `id 0`, `id +0`, `id ' 0'` | the user with this number; a name is tried first, unless there is a `+` |
| `id ''` | `id: '': no such user: No such file or directory` |

- **Without an operand** the groups are those of the process; **with one** they are
  those of the account database, and their order differs.
- **`-Z`** is refused with GNU's text for a system without SELinux.
- The standing list of divergences for coreutils tools applies.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Every measured row, plus rows for a user in several groups, a group on
  two lines, a name made of digits, and a number without a name. The accounts of the
  test come from a preloaded library, as in `cat_system_host_facts`, so that no row
  depends on the machine. No test runs a system tool.
- **AC-2.** A failure of the account database is not reported as "no such user".
- **AC-3.** One native build is tried with `id -u`. The handoff gives the first
  refusal, or that it builds, or that it did not finish and the time.
- **AC-4.** Mutations, each red on a named row: effective and real are exchanged; the
  groups of a named user are those of the process; a missing name ends with exit 0.
  CI is green.

## Stop

- A row needs a host operation that is not there.

Checks: 4 fired: `process_identity` gives the four numbers and the groups; the
look-ups for names come with `RT-HOST-ACCOUNT-NAMES`, which is not built yet.
