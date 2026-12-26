---
id: APP-COREUTILS-CHMOD-TWO-DIFFERENCES
title: "chmod -c and -v report a mode that the file does not have when the system drops a set-ID bit, and clauses such as +t are refused although the umask cannot change them"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CHMOD]
blocks: []
github: null
origin: "Adversary evt_3rmwt2mfy6q4t on landing 9a7f3cd6f; GNU's side of item 2 measured by the Steward. Framed 2026-12-25."
---

# Two differences from GNU in chmod

## Objective

`chmod` reports the mode that a file has after the change, and it carries out every
clause whose result does not depend on the umask.

## Fixed inputs (main `8f4d97ec9`, coreutils 9.7)

1. **The report.** `t` has mode 0620 and a group that the user is not in. The kernel
   then drops the set-group-ID bit without an error.

   | command | GNU | the tool |
   |---|---|---|
   | `chmod -c 2620 t` | nothing, exit 0 | `mode of 't' changed from 0620 ... to 2620 ...` |
   | `chmod -v 2620 t` | `retained as 2620` | `changed from 0620 ... to 2620` |

   GNU looks at the file again after a change to a mode with a set-ID or sticky bit.
   The tool compares with the mode it asked for (`chmod.ken.md:1161`). Its text
   states the case and says that it was not compared with GNU (`:1658`).
2. **The refusal.** Without `u`, `g`, `o` or `a`, the tool refuses every action with
   `depends on the umask` (`:910`). The umask holds only `r`, `w` and `x`. GNU gives
   one result under umask 022, 077 and 777 for each of these:

   | from 6755 (file), 3755 (directory) | file | directory |
   |---|---|---|
   | `+t` | 7755 | 3755 |
   | `-t` | 6755 | 2755 |
   | `+s` | 6755 | 7755 |
   | `-s` | 755 | 1755 |
   | `+st` | 7755 | 7755 |
   | `=` | 0 | 2000 |
   | `=s` | 6000 | 6000 |
   | `=t` | 1000 | 3000 |
   | `+`, `-` | 6755 | 3755 |

   These are the results of the same clause with `a` in front. `=X` does depend on
   the umask: 111, 100 and 0 for the file.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- After a change to a mode with a set-ID or sticky bit, `-c` and `-v` look at the
  file again and report as GNU does.
- An action without a class that names only `s` and `t`, or nothing, means what it
  means with `a`. Any other action without a class stays refused. The text states the
  divergence for those only.

## Acceptance

- **AC-1.** A row for item 1 with `-c` and `-v`: stdout, exit and the mode
  afterwards. A terminal device that the test makes has such a group. If the test
  machine has no file like it, the row says that it was not run and does not pass in
  silence.
- **AC-2.** Rows for the table of item 2, and for `+x`, `=X` and `+xt`, still refused
  with nothing changed.
- **AC-3.** Mutations: report the mode asked for, and AC-1 reddens; treat `=X` as
  `a=X`, and AC-2 reddens. CI is green.
- **Safety.** Every mode change in a test names one path, inside the test's own
  folder. The only exception is AC-1's terminal device: the test names the one that
  it has just opened itself, without `-R`.

## Stop

- The second look can meet another file than the one that was changed. Report it;
  do not add a check that follows links.

Checks: 7 fired: all commands of item 2 ran with coreutils 9.7 under three umasks in
`/workspaces/ken/tmp/stw-chmod2.RxVi`. 4 fired: `file_metadata` is a landed operation
that the tool calls already.
