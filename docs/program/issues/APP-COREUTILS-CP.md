---
id: APP-COREUTILS-CP
title: "The cp client: copy files, and with -r whole directory trees, as GNU cp 9.7 does, with the source's mode and without ever exposing more than the source did"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [RT-SYMLINK-LANE, APP-COREUTILS-RM, CAT-SYSTEM-IO-READ-DIRECTORY-ENTRIES]
blocks: []
github: null
origin: "Cycle 9, filesystem slot (operator 2026-12-18). Steward-framed 2026-12-24; GNU 9.7 measured the same day."
---

# The cp client

## Objective

A new tool, `examples/cp/cp.ken.md`, literate as `examples/rm/rm.ken.md` is.
With `LC_ALL=C`, `cp [-r] [-R] [-f] [-n] [-v] [-T] [-t DIR] [--] SOURCE... DEST`
writes what GNU `cp` 9.7 writes, exits as it does, and leaves the same files.

## Fixed inputs

- **GNU's answers.** `/workspaces/ken/tmp/stw-cp-gnu/measure.sh DIR` prints 80
  cases, with what each one changed; `out.txt` beside it holds them. Each case
  runs in its own new folder under `DIR`. Among them:

| Command | Message or change | Exit |
|---|---|---|
| `cp x n`, `x` has mode 755 | `n` has mode 755 | 0 |
| `cp x b`, `b` exists with mode 644 | `b` keeps 644 | 0 |
| `cp a a` | `cp: 'a' and 'a' are the same file` | 1 |
| `cp a l`, `l` links to `a` | `cp: 'a' and 'l' are the same file` | 1 |
| `cp a dl`, `dl` is dangling | `cp: not writing through dangling symlink 'dl'` | 1 |
| `cp d n` | `cp: -r not specified; omitting directory 'd'` | 1 |
| `cp -f a r`, `r` is read-only | `r` is replaced, mode 644 | 0 |
| `cp -r p n`, `p` has mode 555 | `n` is filled, then has mode 555 | 0 |

- **Operations.** Files and directories: `Capability.Filesystem.Authority`,
  `Capability.System.IO`. `file_metadata` gives the mode, device and inode, so
  the tool can tell that two names are one file.
- **What Ken does not have:** making a link, reading a link's text, creating a
  file with a chosen mode, and the process's file creation mask.

If a fixed input is false on the landed base, stop and report the mismatch.

## Accepted divergences, each with its own row

- **A symbolic link met by `-r`,** as an operand or in the tree, is reported by
  name and not copied, and the exit is 1. GNU copies the link. The same for a
  FIFO, a socket and a device.
- **`cp -r d d/n`:** GNU copies part of the tree and then reports the error. The
  tool reports the same error and copies nothing.
- **The mode of a new file.** The file is made empty, gets its mode, and only then
  receives octets. The execute bits follow the read bits that the mask left, so a
  mask that removes only execute bits gives a wider mode than GNU's.
- An absolute operand is refused, as in `mkdir`. Every other option is refused as
  an unknown option is.

## Acceptance

- **AC-1.** Rows for every case the script prints with an accepted option, in the
  interpreter: stdout, stderr, exit and what is left, modes included. One more
  case for each refused option.
- **AC-2, nothing is lost.** For each case that names one file twice, by path, link
  or hard link, the file is whole afterwards. Mutation: compare names, not device
  and inode; the row for the link reddens.
- **AC-3, nothing is exposed.** A source with mode 600 gives a copy with mode 600
  under mask 022, and the copy has that mode before its first octet. Mutation: set
  the mode last; the row reddens.
- **AC-4.** A file larger than the largest single read is copied in pieces, octet
  for octet. A read that fails half way is reported and the exit is 1.
- **AC-5.** One entry that cannot be copied does not stop the rest of the tree. The
  handoff gives the first native refusal, or that it builds. CI is green.

## Stop

- The tool cannot find out that the destination is the source before it empties it.
- AC-3 cannot be observed from a test. Say what would be needed.

Checks: 4 fired: `Capability.Filesystem.Authority` exports no operation that makes
or reads a link; the host's own link reader is internal. 8 fired: a copy that
empties its own source still exits 0 and prints nothing, so AC-2 compares octets.
