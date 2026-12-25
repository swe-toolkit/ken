---
id: RT-FS-READ-OF-A-REMOVED-DIRECTORY
title: "Reading a directory that another process has just removed gives an error, where the C library gives the end of the directory. ls and du then fail where GNU succeeds"
status: ready
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [CAT-SYSTEM-IO-READ-DIRECTORY-ENTRIES]
blocks: [APP-COREUTILS-RM-VANISHED-DIRECTORY]
github: null
origin: "Adversary evt_62xtsvbz2qjg6, hunt of 7227eb3d7. Steward-framed 2026-12-25."
---

# A removed directory reads as empty

## Objective

`readDirectoryBatch` on a directory that was removed after it was opened answers
`DirectoryEnd`, in both lanes.

## Fixed inputs

- Linux answers `ENOENT` when a removed directory is read. The C library takes
  that as the end. `read_directory_batch` (`crates/ken-host/src/lib.rs`) passes it
  on as an error. Both lanes use this function.
- With the first read held back and the directory removed meanwhile
  (Adversary, under `ken run`):

| | GNU 9.7 | Ken |
|---|---|---|
| `ls t/d` | silent, exit 0 | `ls: reading directory 't/d'`, exit 2 |
| `du -b t/d` | `0 t/d`, exit 0 | that line, then a message, exit 1 |

- The same function asks for the status of an entry whose type the read did not
  give. That question can also answer `ENOENT`, for an entry that has gone. It is
  another case: the directory has not ended.
- Spec `38-ffi-io.md` §1.14.2 says that a zero-byte fill yields the end, and that an
  error is not sticky. It does not name this case.
- Repro: `/workspaces/ken/tmp/adversary-scratch/rm-f-vanished/delay.py`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Whether `ENOENT` from the read itself can mean
  anything but a removed directory, and what an entry that has gone before its
  status is asked for should give: left out, or an error as today. The spec
  sentence goes to the spec enclave.
- **AC-1.** A row in each lane opens a directory, removes it, and reads: it gets
  `DirectoryEnd`, and again on the next read. The row makes the change itself,
  without timing.
- **AC-2.** An open of a directory that is not there is still refused.
- **AC-3.** Undoing the repair turns the AC-1 rows red. CI is green.

## Stop

- A read that failed for another reason could be taken for the end, so that a tool
  would leave out entries without a word.

Checks: 2 fired: `read_directory_batch` is the one reader; the search found no
other in `crates/`. 3 fired: `docs/program/issues/` has no node for this case.
