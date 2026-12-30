---
id: RT-FS-CHANGE-OWNER
title: "A Ken program can read the owner and the group of a file and cannot set them: chown and chgrp cannot be written, and cp -p loses the group"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-HOST-ACCOUNT-NAMES, RT-FS-SET-TIMES]
blocks: [APP-COREUTILS-CHOWN, APP-COREUTILS-CP-AND-INSTALL-SET-OWNERS]
github: null
origin: "ergo-implementer 2026-12-29, evt_47px43cb3h3w8 (cp -p). Operator 2026-12-18: coreutils cycle, filesystem slot. Steward-framed 2026-12-29. L3."
---

# Set the owner and the group of a file

## Objective

A Ken program that holds the right for it sets the owner, the group, or both, of an
entry, in `ken run` and natively, with the same answers and the same errors.

## Fixed inputs

- **What exists.** `file_metadata` gives both numbers. No operation in spec 38 sets
  one.
- **ADR 0019 §1 asks for a decision first:** `chown` and `chgrp` need "a separate
  `CHANGE_OWNER` right, a principal and user-namespace model, a privilege contract".
- **What Linux allows a user without privilege:** to give an own file to another
  group that the user is in, and nothing else. Measured: `cp -p` of GNU keeps such a
  group (`evt_47px43cb3h3w8`).
- **Linux clears** the set-user and set-group bits of a file when its owner or group
  changes, so the order of this operation and `change_mode` matters.
- **Who needs it:** `chown`, `chgrp`, `cp -p`, `install`.
- **The model to follow:** `set_times` and `set_entry_times`: one operation on the
  held entry, a link followed or taken itself by choice, and a value that says
  "leave it".

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The right; what the spec says about privilege
  and user namespaces; the form of "leave it"; numbers that do not fit; which bits of
  the mode are lost and how a program learns of it; the text for spec 38, chapter 62
  and ADR 0019.
- **AC-1.** Rows in both lanes: both left as they are; the group set to the one that
  it has; a group that the user is not in, and another owner, refused with the
  system's answer; a link followed and taken itself; without the right, refused
  before the system is asked.
- **AC-2.** The arguments of the system call are looked at in the rows, because a
  test has one user and may have one group.
- **AC-3.** Mutations, each red in its row: owner and group exchanged; "leave it"
  becomes number 0; the right is not asked for.
- **AC-4.** Text of the spec and seeds land with the code. CI is green.

## Stop

- It needs more than one new right.

Checks: 3 fired: spec 38, chapter 62, ADR 0017 and ADR 0019 were searched for an
operation or a right that changes an owner; ADR 0019 leaves it out by name.
