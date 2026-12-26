---
id: APP-COREUTILS-RM-VANISHED-DIRECTORY
title: "Two rm -rf on one tree fail and can leave it behind, and with POSIXLY_CORRECT set rm d -r removes a tree that GNU keeps"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [RT-FS-READ-OF-A-REMOVED-DIRECTORY, CAT-PROCESS-ENVIRONMENT-LOOKUP]
blocks: []
github: null
origin: "Adversary evt_62xtsvbz2qjg6, hunt of 7227eb3d7. Steward-framed 2026-12-25."
---

# rm under -f, when something else removes the tree

## Objective

`rm -f` says nothing about a directory that went away while it worked, and `rm`
removes nothing that GNU would keep because of `POSIXLY_CORRECT`.

## Fixed inputs (`7227eb3d7`, `examples/rm/rm.ken.md`; Adversary, `ken run`)

- **Two `rm -rf t` at once**, `t` holding 12 directories with an empty one in each:

| | pairs | pairs with a failed run | pairs that left `t` |
|---|---|---|---|
| GNU 9.7 | 25 | 0 | 0 |
| the tool | 9 | 9 | 4 |

- **Cause.** `remove_tree` answers `Unread` with `report`, which does not ask about
  `-f`. Every other absence goes through `fail`, which does. `report` also marks the
  entry as stayed, so the parent is not tried.
- After `RT-FS-READ-OF-A-REMOVED-DIRECTORY` the read no longer fails so. **The open
  still can:** the directory may go between `look` and the open.
- **`POSIXLY_CORRECT=1 rm d -r`**: GNU ends the options at the first operand, says
  that `d` is a directory and that `-r` is not there, exits 1 and keeps `d`. The tool
  removes `d` and exits 0. `mv` and `wc` honour the variable.
- `cat`, `split` and `csplit` state that they ignore it. These tools also read
  options after an operand and say nothing: `base32`, `base64`, `date`, `du`,
  `expand`, `ls`, `mkdir`, `numfmt`, `sleep`, `sort`, `stat`, `tee`, `unexpand`. The
  list is from a search for the name, so check each one.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Under `-f`, a directory that has gone before its open, and one that has
  gone before its read, are both silent, exit 0, and the parent is then removed.
  Without `-f` both are reported, with exit 1. Each is a row that makes the change
  itself, without timing.
- **AC-2.** The Adversary's `pair.sh` with 25 pairs: no failed run, no tree left.
  State the result in the handoff; it is not a CI row.
- **AC-3.** `rm` honours `POSIXLY_CORRECT`, even empty, by the shared look-up. Rows:
  `d -r`, `-r d`, `d -- -r`, each against GNU.
- **AC-4.** Each other tool on the list says in one sentence that it ignores the
  variable. A tool that would destroy or overwrite a file that GNU keeps honours it
  instead; `tee f -a` and `sort` with `-o` after an operand are the ones to check.
- **AC-5.** Two mutations, each red: answer the open's refusal with `report`; read
  options after the first operand. CI is green.

## Stop

- `-f` would hide a directory that is there and cannot be read.

Checks: 3 fired: `POSIXLY_CORRECT` was searched for in `examples/`; the list above is
its result.
