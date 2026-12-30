---
id: APP-COREUTILS-RUN-AS-ROOT
title: "The coreutils tools run as root, and do there what GNU does"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CP-KEEPS-A-FILE-NAMED-THROUGH-A-LINK, APP-COREUTILS-NICE]
blocks: [APP-COREUTILS-A-SIGNAL-REACHES-THE-COMMAND, APP-COREUTILS-ABSOLUTE-PATHS, APP-COREUTILS-CP-CHOWN-AND-INSTALL-DIFFERENCES, RT-FS-NAMES-FROM-AN-OPEN-FOLDER]
github: null
origin: "Operator 2026-12-30: \"yes, the coreutils tools should be able to run as root.\" Steward-framed the same day. L3b."
---

# The coreutils tools as root

## Objective

Every coreutils tool in `examples/` runs when the effective user is 0. Where GNU does
something else for root than for a user, the tool does it too, or its page states the
difference.

## Settled inputs

- **The marker.** Ken ends a program whose effective user is 0 before `main`, with
  exit 1, unless its header ends in `RootExecution Allow` (`spec/30-surface/33`
  §3.2.1, `38` §1.10.1). It is one word in the header. No rule, no right and no
  compiler code changes. A copy of `mkdir` with the marker ran as root in a user
  namespace on 2026-12-30; the page on main was refused.
- **Which tools.** Every folder of `examples/` that has the name of a GNU coreutils
  tool, the thirteen plain `.ken` files (`cksum`, `comm`, `sum` and others) and
  `nice` included. `id`, `whoami`, `groups`, `nproc`, `uname` and `tr` have the
  marker. **Not:** `kv_service`, `line_service`, `file_service`, `datagram_probe`,
  `tree_mirror`, `tree_verify`, `supervisor`, `rosetta`. The operator spoke of the
  coreutils tools.
- **Later coreutils tools** get the marker from the start.
- **What a tool can reach does not grow.** Its paths stay under the folder in which
  it is started, for root too. So `/etc/hosts` as an operand stays `Capability
  denied`, and `--preserve-root` still matters only if `/` is that folder.
- **Pages that say otherwise today:** `chown` (line 25 and "Root cannot run it"),
  `chgrp` (line 17 and "Root cannot run it"), `cp` ("The owner").
- **How to play root in a test.** `tests/support/stated_owners.rs` with
  `fixtures/coreutils_chown/owners.c` states the asker and answers
  `geteuid` for GNU's tools and for Ken's. No test may need `sudo`, a real root or a
  user namespace: CI's machine may refuse the last one.

## Deliverable

1. The marker in each of these headers.
2. **GNU as root, tool by tool.** Run the commands of the recorded rows with GNU 9.7
   once as a user and once as root. Where only the kernel's answer differs (root
  reads a file of mode 000), nothing is to be done. Where the tool itself decides
  otherwise, the Ken tool follows. One such place is known: `cp -p`
  reports a change of owner that the system refuses, where a user gets no message.
3. The three pages say what is true now. A sentence that says who may do something
   names root.

## Acceptance

- **AC-1.** One test goes over the folders of `examples/` and starts each coreutils
  tool as root with a harmless command, such as `--version` or no operand. It fails
  for a tool without the marker, and for a new coreutils folder that is not in its
  list. Exit 1 with `root execution denied` on the base for all but the six.
- **AC-2.** The marker is not on any other example.
- **AC-3.** `chown` and `chgrp` as root give a file to any user and group: recorded
  rows, as GNU.
- **AC-4.** `cp -p` and `cp -a` as root: a row where the change is refused prints
  GNU's message and has GNU's exit code. The same row as a user prints nothing.
  `install -o` has the same message and exit code for both (amended 2026-12-30,
  `evt_5m17yrw94t3yn`). The question of `cp -i` has a row as root and one as a user.
- **AC-5.** The table of deliverable 2, tool by tool, in the handoff: which commands
  differ for root, and whether the kernel or the tool decides.
- **AC-6.** All rows of today stay as they are.

- **AC-7.** The pages of `chown`, `chgrp`, `cp` and `chmod` say what can happen when
  root walks a tree that somebody else may write to (Architect,
  `evt_3wq4e61484z5g`): a folder replaced by a link while the walk runs leads it
  elsewhere below the working folder. `RT-FS-NAMES-FROM-AN-OPEN-FOLDER` closes it.

## Stop

- A tool as root reaches anything outside the folder in which it was started.
- The tool must know that it is root, and has no way to ask. `install` asks today
  with `identity_effective_user`; if another tool needs a new declaration in its
  header, say so before writing it.

If deliverable 2 takes longer than a turn, hand off the marker, the three pages and
AC-1 to AC-3 first, and the rest as a second candidate.

**Rules for every command:** no `sudo`, and nothing as the real root of this machine.
Generated commands stay inside the test's own folder (`agent/COORDINATION.md` §12). A
user namespace (`unshare -r`) is allowed for measuring here; root in it still owns
your files, so the same rule holds.
