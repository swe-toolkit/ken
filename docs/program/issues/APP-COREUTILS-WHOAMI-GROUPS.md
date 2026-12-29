---
id: APP-COREUTILS-WHOAMI-GROUPS
title: "Add whoami and groups, and move what they share with id into the catalog"
status: active
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-ID]
blocks: [APP-COREUTILS-ID-OF-USERS-THAT-SHARE-A-NUMBER, APP-COREUTILS-LS-LONG-AND-ORDER, CAT-COLLECTIONS-CONTAINS-IN-ITS-PLACE]
github: null
origin: "Operator 2026-12-18: coreutils cycle, process slot. Steward measured GNU whoami and groups 9.7 here, LC_ALL=C, 2026-12-29. Steward-framed 2026-12-29. L3b."
---

# whoami and groups

## Objective

Two new literate tools, `examples/whoami/whoami.ken.md` and
`examples/groups/groups.ken.md`, that answer as GNU's do. What they and `id` have in
common stands once, in the catalog, with its laws.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

All measured cases are in `/workspaces/ken/tmp/stw-whoami-gnu.vAnD/table.txt`; the
commands are in `run.sh` beside it. The ones that shape the tools:

| command | result |
|---|---|
| `whoami`, `whoami --` | the name of the effective user |
| `whoami x`, `whoami x y` | `whoami: extra operand 'x'` and the hint, exit 1 |
| `groups` | the names of the process's groups, separated by a space |
| `groups root nosuch node` | `root : root`, `groups: 'nosuch': no such user`, `node : ...`, exit 1 |
| `groups 0`, `groups +0`, `groups ''` | `no such user`: a number is not tried, unlike `id` |
| `groups root -x` | the option is refused before a line is written |
| the same with `POSIXLY_CORRECT` | `root : root`, then `'-x': no such user` |

- **Not measured, as no machine here shows it:** a user or group number without a
  name. For `whoami` GNU documents a message and exit 1. For `groups` the number is
  printed with a message, exit 1, as `id -Gn` does.
- **`id`** (`d75f6409f`) has the parts: `process_groups`, `own_groups_first` and
  `after_own` with their laws, `name_of`, `no_name_for`.
- The standing list of divergences for coreutils tools applies, and so do the two
  that were accepted for `id` and concern groups that cannot be read.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Every measured row, plus rows for a number without a name and a failing
  account database, with the library of stated accounts of `cat_coreutils_id`. That
  library is shared, not copied. No test runs a system tool.
- **AC-2.** No function that `id` has stands a second time in an example. What more
  than one tool needs is in a catalog package with its laws, and `id` imports it. Its
  299 rows stay as they are.
- **AC-3.** One native build of each is tried. The handoff gives the first refusal,
  or that it builds, or that it did not finish and the time.
- **AC-4.** Mutations, each red on a named row: `whoami` prints the real user;
  `groups` tries a number; a missing user ends with exit 0. CI is green.

## Stop

- The shared part would need a capability or an effect that one of the three tools
  does not have today.

Checks: 4 fired: the parts of `id` were read by name at `d75f6409f`. 6 fired: 28
commands were run; the two cases without a name were not, and the frame says so.
