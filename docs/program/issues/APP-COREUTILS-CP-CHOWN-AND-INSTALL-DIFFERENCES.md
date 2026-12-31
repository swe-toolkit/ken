---
id: APP-COREUTILS-CP-CHOWN-AND-INSTALL-DIFFERENCES
title: "cp --parents copies a file onto itself through a link, and chown -RLh and install -d name the wrong step"
status: active
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CP-AND-INSTALL-SET-OWNERS, APP-COREUTILS-CP-INTO-A-LINK-TO-ITS-FOLDER, APP-COREUTILS-CP-KEEPS-A-FILE-NAMED-THROUGH-A-LINK, APP-COREUTILS-RUN-AS-ROOT]
blocks: []
github: null
origin: "Architect 2026-12-30, evt_3qq1nkzs121me (five older differences of cp), and Adversary, evt_2eyhe53mg2hpb point 2 (chown, chgrp). Steward ran four of the commands with GNU 9.7 and with Ken's UNION-63 build and framed it the same day. install -d: Adversary evt_2mrrznmprcnc3. L3b."
---

# Three small repairs of cp, chown and install

## Objective

`cp --parents` sees that source and copy are one file when the target is a link to
the source's own folder. `chown` and `chgrp` say that they cannot reach an entry
when it was the look at a link that failed. `install -d` with an owner names the
owner in its error, as GNU does.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

Run as an ordinary user; output in `/workspaces/ken/tmp/stw-cpowner.ej6T/*.txt`.
`cur` is a link to `.`, `d/loop` a link to itself, `d/l` a link into a folder
without rights.

| Command | GNU | Ken |
|---|---|---|
| `cp -bv --parents x cur` | `'x' and 'cur/x' are the same file`, exit 1, nothing changes | makes `x~` and a new `x`, exit 0 |
| `chown -RLh :GROUP d` and `chgrp -RLh GROUP d` | `cannot access 'd/loop': Too many levels of symbolic links`, `cannot access 'd/l': Permission denied`, exit 1 | `changing group of 'd/loop': …`, `changing group of 'd/l': …`, exit 1 |
| `cp -r --parents s/. e` | `cannot create directory 'e/s/.': File exists`, exit 1 | copies, exit 0 |

- **Cause in `cp`:** `is_in_directory` is false under `--parents`, also for a source
  of one name, so the link itself is compared.
- **Cause in the owner tools:** `needs_no_look`
  (`catalog/packages/Capability/Filesystem/OwnerChange.ken.md:751`) does not ask
  whether the walk follows links. With `-L` it does, and GNU looks at each target.
- **`install -d` with `-o` or `-g`** (Adversary; six commands with both answers in
  `/workspaces/ken/tmp/adversary-scratch/install-d-with-an-owner/`): GNU says
  `cannot change owner and permissions of 'x'` for every failure on a directory. Ken
  says `cannot change permissions of 'x'` if the look-up or the change of the mode
  fails. The three calls of `cannot_change` for directories
  (`examples/install/install.ken.md:2473`, `2587`, `2679`) do not ask whether an
  owner was given. For a file GNU has the short text too.
- **A new directory whose owner is refused:** GNU leaves what MODE gives to the owner
  (1700 for `-m 1777`, 400 for `-m 444`), Ken 700. A line on the page, no repair.
- **`cp` overwrites a file** that it finds in a folder it has just made for this
  source. GNU says `File exists` (Architect `evt_3wq4e61484z5g`).
- **Three more differences of `cp`** get a line on the page, no repair:
  `cp -dvb --backup=numbered b b l` where `b` has a second name (GNU fails in its
  own backup); `cp -T -f -b b e/ld/` with `ld` a link to a folder (`Is a directory`
  here, `Not a directory` in GNU); `cp -rvub --backup=numbered -L` with a link back
  to its own folder (one `(unbackup)` line is missing).
- **`cp --preserve=mode a b`** where `b` is another user's and has the right mode
  already: GNU ends with 1 (`preserving permissions for 'b': Operation not
  permitted`), Ken with 0, since nothing is left to do (Adversary
  `evt_22pwtgwmqr2t8`). A line in "What another user has", no repair.

- **`cp -a` and `cp -rp` into a folder that is there** change its owner although it
  is right already, and end with 1 if the system refuses the call (Adversary
  2026-12-30, `evt_2vxhmqh4ww2dq`). GNU makes no call then. A file is asked first
  (`changes_hands`), a folder is not (`settle_directory`). GNU does make the call for
  a folder that it has just made. Commands and answers:
  `/workspaces/ken/tmp/adversary-scratch/cp-changes-an-owner-that-is-right/`.
- **As root that is worse** (Adversary, `evt_5bs5xjy7vz5ch`). Since the tools run as
  root, a root without `CAP_CHOWN` gets `failed to preserve ownership` and exit 1
  where GNU ends with 0. After the refused call the tool gives no mode either, so
  a folder that was there with mode 755 stays open although its source has 700. The
  page says that the copy stays closed then, which holds only for a new folder.
  Commands:
  `/workspaces/ken/tmp/adversary-scratch/cp-as-root-and-a-folder-with-the-right-owner/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** `cp -bv --parents x cur` answers as GNU and changes nothing; so do the
  forms without `-b`, with a second source after it, and with a source in a folder
  that the link leads back to. Mutation: compare the link again; a row is red.
- **AC-2.** `chown` and `chgrp` with `-RLh` give GNU's message for both links. With
  `-RPh` and `-RHh` the messages stay as they are, each with a row recorded from
  GNU. Mutation: leave out the question about the walk; a row is red.
- **AC-3.** `cp -r --parents s/. e` and the four others stand on the page of `cp`,
  each with the command and both answers, and `s/. e` has a row.
- **AC-4.** `install -d -g` on a link that leads nowhere, on a link to itself and on
  a directory whose mode may not be changed gives GNU's text; without `-o` and `-g`,
  and for files, the text stays. Each has a row. The mode of a new directory whose
  owner is refused stands on the page with a row.
- **AC-5.** The page of `tail` gives its first native refusal as it is since
  UNION-65: E0079, `[host_computation_as_data]`, in `tail_each`. The page gives no
  time. The old one (`repeat_more`, formal parameter 4) is gone.
- **AC-6.** A file that appears in a folder which `cp -r` has just made is left
  alone, with GNU's message and exit 1. A row stops the copy between the two steps.
- **AC-7.** The other rows of `cp`, `chown`, `chgrp` and `install` stay as they
  are. CI is green.

- **AC-8.** `cp -rp s/. d` and `cp -a -T s d` with `d` there and of the right owner
  make no call that changes an owner, and end with 0 where the host refuses such a
  call; for a new folder the call and its message stay. Rows with the stated owners
  of the test. One row runs as root with the change refused, the owner right and the
  source folder of mode 700: exit 0, and the folder has 700, as with GNU. The page
  says what a folder keeps that was there, has another owner and may not get the new
  one; a row recorded from GNU shows it. Mutation: leave the question out; a row is
  red.

## Stop

- The repair of `cp` makes a second look at a file between the comparison and the
  copy that the tool does not make today.

Checks: 7 fired: the four commands were run with GNU and with Ken; the table is what
they printed. 3 fired: `chown` and `chgrp` share `OwnerChange`, so both were run.
