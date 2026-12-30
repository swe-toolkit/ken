---
id: APP-COREUTILS-CP-AND-INSTALL-SET-OWNERS
title: "cp -p loses the group of a file, and install refuses -o and -g"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CHOWN, APP-COREUTILS-INSTALL, RT-FS-CHANGE-OWNER]
blocks: [APP-COREUTILS-CP-CHOWN-AND-INSTALL-DIFFERENCES, APP-COREUTILS-CP-INTO-A-LINK-TO-ITS-FOLDER, APP-COREUTILS-CP-KEEPS-A-FILE-NAMED-THROUGH-A-LINK]
github: null
origin: "AC-6 and AC-7: Adversary 2026-12-30, evt_3h16yzxtatt1d. ergo-implementer 2026-12-29, evt_47px43cb3h3w8 (cp -p). Steward measured GNU cp and install 9.7 here, LC_ALL=C, 2026-12-30. Steward-framed the same day. L3b."
---

# Owners in cp and install

## Objective

`cp -p`, `cp -a` and `cp --preserve=ownership` keep the owner and the group of what
they copy as GNU does, and `install -o` and `-g` set them. One divergence of `cp` and
one of `install` go away.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

**All 55 measured commands** are in `/workspaces/ken/tmp/stw-keepowner-gnu.dZLj/`:
`out.txt`, made by `m.sh` from `cmds`. What shapes the change:

- **`cp` says nothing when it may not:** a file of root copied with `-p` or with
  `--preserve=ownership` belongs to the user then, exit 0.
- **The bits:** a file with mode 6755 and another group keeps 6755 with `-p`, and
  gets 755 with `--preserve=ownership` alone. So the owner is set before the mode.
- **`cp -a`** gives a copied link the group of the link.
- **`install` does say it:** `cannot change ownership of 'c': Operation not
  permitted`, exit 1, and the file stays there with mode 600. For a folder of `-d` it
  is `cannot change owner and permissions of 'nd'`, and the folder has mode 700.
- **`install -d`** gives only the last folder of a path the group; those made on the
  way keep the user's.
- **`install -g ''` and `-o node:python`** are errors; the words of `chown` do not
  count here. `-m 6755 -g python` ends with 6755.
- **`install -C`** copies again if the group is another.

**A divergence to state,** with a row: `install -o 4294967295` is taken by GNU and
changes nothing. Ken refuses the number, as `chown` does.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Every command of the record matches GNU's exit, both streams and what the
  files are afterwards, but for the divergence. Expected answers are recorded
  constants; no test runs a system tool.
- **AC-2.** CI's user may have one group. The rows look at the system calls in their
  order, with answers given by the test, as those of `install` do. Amended
  2026-12-30: two entries of one folder that the tool walked may change places, each
  with all that lies below it, since the host lists them; GNU gives both orders. All
  else keeps its order, with link options too.
- **AC-3.** At no moment does the new file have a right that the end does not give: a
  row watches the calls for `cp -p` of a file with mode 6755 and another group, and
  for `install -m 6755 -g`.
- **AC-4.** The other rows of `cp` and `install` stay as they are.
- **AC-5.** Mutations, each red on a named row: the mode before the owner; `cp`
  reports a refusal; `install` passes over one. CI is green.
- **AC-6** (added 2026-12-30). `install -C` copies again if the source has a
  set-user-ID, set-group-ID or sticky bit, also when all else is right: rows for two
  of the bits, for the same source given twice, and a plain source as control. GNU's
  answers: `/workspaces/ken/tmp/stw-inst.cwR3`.
- **AC-7** (added 2026-12-30). `install` into a link that leads to its own folder and
  that the command itself removes makes the file, also with `-b`. No new host
  operation.

## Stop

- The words for an owner of `chown`'s package cannot be used for a single name or
  number.

Checks: 6 fired: 55 commands were run; each names files in the folder of the run or
reads `/etc/hostname`. 4 fired: `change_owner` and `change_entry_owner` are on the
base of `APP-COREUTILS-CHOWN`.
