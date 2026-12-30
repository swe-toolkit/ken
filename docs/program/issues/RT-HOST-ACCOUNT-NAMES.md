---
id: RT-HOST-ACCOUNT-NAMES
title: "A Ken program knows the numbers of users and groups and cannot find their names: id, whoami, groups and the default output of stat cannot be written"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-FS-SET-TIMES]
blocks: [APP-COREUTILS-CHOWN, APP-COREUTILS-ID, RT-FS-CHANGE-OWNER, RT-HOST-NICENESS]
github: null
origin: "Operator 2026-12-18: coreutils cycle, process slot. Operator 2026-07-16: libc/NSS is the right way to ask for account facts. Steward-framed 2026-12-29. L3."
---

# Find the names of users and groups

## Objective

A Ken program asks the system for the name that belongs to the number of a user or a
group, for the number that belongs to a name, and for the groups of a user, in
`ken run` and natively, with the same answers and the same errors.

## Fixed inputs

- **What exists.** `process_identity` gives numbers only (spec 38; catalog
  `Capability.System.Host`), and `file_metadata` gives the numbers of a file's owner
  and group. No operation gives a name.
- **The boundary is there, and it is narrow.** `crates/ken-host/src/account_db_v1.rs`
  is the only module that calls the account database. It calls `getpwuid_r`, for the
  home folder of the effective user, once at start (ADR 0020). Its rules hold here
  too: a buffer that grows to a fixed limit, a check that the answer points into the
  buffer, a copy of the octets before the buffer goes.
- **No reading of `/etc/passwd` by hand.** ADR 0020 rejects it, and a Ken program run
  from a shell may not open an absolute path.
- **Who needs it:** `id`, `whoami`, `groups`; `stat` for `%U`, `%G` and its default
  output, which it refuses by name today; later `ls -l`, `chown` and `chgrp`.
- **The model to follow:** `process_identity`, which reads a fact anew on each call,
  and the list of places in `RT-FS-SET-TIMES` that the compiler does not point out.

If a fixed input is false on the landed base, stop and report the mismatch.

## Ruling

AC-0 is ruled in `evt_23h80vzcyqmfe` on the proposal `evt_15w51vh1pg1pr`: five
look-ups over three host operations, `Ok None` for an account that does not exist,
the label `System` without a capability. Its rows and mutations count as part of the
acceptance.

## Acceptance

- **AC-0 (Architect), before code.** The operations and their types: which of the
  five look-ups there are (user by number, user by name, group by number, group by
  name, groups of a user), and which fields an answer holds; that an account which
  does not exist is an answer of its own and not an error; a name with a zero octet
  or an empty name; the limits; whether the visit is `System`; the text for spec 38;
  the change to ADR 0020, whose trust statement speaks of the home folder only.
- **AC-1.** Rows in both lanes: user 0 and group 0 by number and by name; the user
  who runs the test; a number and a name that nobody has. The expected values come
  from a direct call of the C library in the test, not from a tool of the machine and
  not from fixed text, since the accounts of a CI machine are not ours.
- **AC-2.** Rows with a scripted database, as `account_db_v1` has them: a record that
  needs a second and larger buffer, one over the limit, a failure of the database, an
  answer that points outside the buffer, a name that is not UTF-8, and a user with
  more groups than the first buffer holds.
- **AC-3.** The groups of a user are in the order of the system and hold the user's
  own group.
- **AC-4.** Mutations, each red in its row: user and group are exchanged; the failure
  of the database reads as "no such account"; the last group is left out.
- **AC-5.** Catalog readers with their laws in `Capability.System.Host`, text of spec
  38 and seeds land with the code. The handoff names the tests that search for host
  operations and were run. CI is green.

## Stop

- It needs a file format read by Ken, a second crate for the account database, or
  libc calls outside `account_db_v1`.
- A program that does not ask for a name needs another library, another argument to
  the linker, or another start sequence. (Amended 2026-12-29: more names imported
  from the same C library are no reason to stop.)

Checks: 3 fired: spec 38, the prelude, `ken-host` and the catalog were searched for
an operation that gives a name; only `account_db_v1` reads the account database.
4 fired: `id` is not framed first, because this is missing.
