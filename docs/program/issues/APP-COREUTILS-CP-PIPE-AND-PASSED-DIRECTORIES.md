---
id: APP-COREUTILS-CP-PIPE-AND-PASSED-DIRECTORIES
title: "cp -al refuses to put a named pipe in the place of a file, and cp --parents --preserve=mode leaves new directories at mode 700 after an error"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CP-REPLACING]
blocks: []
github: null
origin: "Adversary evt_776ghzqwmmpqg (hunt of UNION-50), 2026-12-29: 3,300 random commands beside GNU 9.7. Steward-framed 2026-12-29. L3b."
---

# Two cases in which cp still differs

## Objective

Both commands do what GNU 9.7 does, and each has a recorded row.

## Fixed inputs (`24324d196`, `examples/cp/cp.ken.md`)

| Command | GNU | Ken |
|---|---|---|
| `cp -al s/a/p out/n`, `p` a named pipe, `out/n` a file | the link is made, exit 0 | `File exists`, exit 1 |
| `cp --parents --preserve=mode s/a/f/x out`, `f` a file | exit 1; `out/s` and `out/s/a` have mode 755 | exit 1; they have mode 700 |

- **First.** With a symbolic link in the place of the pipe both replace the file;
  with a plain file both say `File exists`. By reading: `over_link` counts only a
  symbolic link as copied. GNU's answer fits "links are not followed, and the source
  is not a plain file".
- **Second.** Only with `--preserve=mode` and without `ownership`: with `-p` and `-a`
  GNU leaves 700 too. If the last name is missing, both finish the directories. By
  reading: `no_attributes` in `pass_new` ends the operand before `finish_passed`.
- Commands with controls:
  `/workspaces/ken/tmp/adversary-scratch/cp-parents-leaves-a-working-mode/run.sh`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** A recorded row for each command and for each control named above. Before
  the rows are written, GNU is measured for the other special files that a test can
  make without rights, and for `-p` beside `--preserve=mode`.
- **AC-2.** The rows of `cat_coreutils_cp` and `cat_coreutils_cp_links` stay as they
  are, or the handoff names the one that recorded the wrong answer.
- **AC-3.** Mutations, each red: only a symbolic link counts; the directories passed
  keep mode 700 at the error of the second command. CI is green.

## Stop

- GNU's answer hangs on something that no host operation shows: then the page states
  the difference.

Checks: 6 fired: 3,300 random commands ran; 29 results were read one by one. 9 fired:
each case has controls that differ in one place.
