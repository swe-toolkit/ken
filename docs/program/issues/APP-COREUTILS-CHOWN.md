---
id: APP-COREUTILS-CHOWN
title: "Add chown and chgrp: give files another owner or group, one by one or a whole tree"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [RT-FS-CHANGE-OWNER, RT-HOST-ACCOUNT-NAMES]
blocks: [APP-COREUTILS-CP-AND-INSTALL-SET-OWNERS]
github: null
origin: "Operator 2026-12-18: coreutils cycle, filesystem slot. Steward measured GNU chown and chgrp 9.7 here, LC_ALL=C, 2026-12-30. Steward-framed the same day. L3b."
---

# chown and chgrp

## Objective

Two literate tools, `examples/chown/chown.ken.md` and `examples/chgrp/chgrp.ken.md`,
that change the owner and the group of entries as GNU does. They are the first
programs that use `change_owner` and `change_entry_owner`.

## The options, the same for both

`-c`, `-v`, `-f`, `-h`, `--dereference`, `-R`, `-H`, `-L`, `-P`, `--from`,
`--reference`, `--preserve-root`, `--no-preserve-root`, with their long names.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

**215 measured commands** are in `/workspaces/ken/tmp/stw-chown-gnu.xYnM/`:
`out.txt` (from `cmds`) and `out2.txt` (from `cmds2`), made by `m.sh`: command, both
streams, exit, and each entry whose owner, group or mode differs from the start. In
the four commands of `out.txt` and `out2.txt` that end in `chmod` without `exit $e`,
the exit is that of `chmod`; `out2.txt` holds the reading ones again with their own
exit. What shapes the tools:

- **The words of an owner:** `u`, `u:g`, `:g`, `u:` (the user's login group), `:` and
  the empty word (change nothing). `.` for `:` is taken with a warning. A name counts
  before a number, and `+996` is always a number. `4294967295` and more are refused
  as an unknown name. `1000:` is `invalid spec`.
- **Nothing to change is still a call:** `chgrp node s` on an own file of group
  `node` clears its set-user and set-group bits. Without `x` for the group, the
  set-group bit stays. The tool does not repeat or undo what the system clears.
- **`--from`** leaves an entry alone whose owner or group is another. It is no error.
- **`-v` and `-c`** have one line for each entry: changed, retained or failed. The
  words after "from" and "to" show what the command named: `:python`, `node:python`,
  `node`. `chown :996` speaks of a "group", `chown :python` of "ownership".
- **`-R`** takes what is in a folder before the folder. A link is changed itself with
  `-P`, which is the default. `-H` follows the operands, `-L` all links, the last one
  counts. `-R -L` stops at a link that leads back up, and says nothing.
- `-R --dereference` without `-H` or `-L` is refused.

**Divergences to state,** each with a row:

- The order of the entries in a folder is that of `examples/chmod`.
- `/` and every other absolute operand are refused by the host, since a program has
  no right outside its folder. So `--preserve-root` is taken and has nothing to do.
- GNU prints a number from unset memory for `-v` on a link that leads nowhere
  (`from 3921206832`). The tools print the line without "from".
- The standing list for coreutils tools applies.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- What both tools need stands once in the catalog: the words of an owner, the lines
  of `-v`, and one walk through a tree with `-H`, `-L`, `-P` and the check for a link
  that leads back up. No landed tool has such a walk to import: that of
  `examples/chmod` never follows a link inside the tree, and those of `cp` and `ls`
  are bound to their work. `chmod`, `cp` and `ls` stay as they are.
- The walk takes what is done with an entry as a parameter, so that a later tool can
  use it. If the language stands in the way, say how, and give the two tools the walk
  for this one purpose.

## Acceptance

- **AC-1.** Every command of the record outside the divergences matches GNU's exit,
  both streams and what was changed, in `ken run`. Expected answers are recorded
  constants. No test runs a system tool.
- **AC-2.** The rows do not need a user with several groups, nor accounts named as
  here: CI's user may have one group. Where that matters, a row looks at the
  arguments of the system calls in their order, with the system's answer given by the
  test, as the rows of `install` do.
- **AC-3.** Laws: the words of an owner that hold no name or number change nothing;
  and an entry that `--from` leaves out leads to no call.
- **AC-4.** One native build of `chgrp` is tried. The handoff gives the first
  refusal, or that it builds, or that it did not finish and the time.
- **AC-5.** Mutations, each red on a named row: owner and group exchanged; a link is
  followed with `-R` alone; `--from` compares the owner only; a call is left out
  where nothing changes. CI is green.
- **Safety:** each operand of a test lies in the folder that the test made
  (`COORDINATION.md` §12). No test names `/` or another absolute path.

## Stop

- An answer of GNU needs a host operation that Ken does not have.

Checks: 4 fired: `change_owner`, `change_entry_owner` and the look-ups of accounts
stand in the catalog on the base. 6 fired: 215 commands were run; none names an
absolute path. 3 fired: `examples/` and `catalog/` were searched for a walk; `chmod`,
`rm`, `du`, `cp` and `ls` have one each, and none can be imported for this.
