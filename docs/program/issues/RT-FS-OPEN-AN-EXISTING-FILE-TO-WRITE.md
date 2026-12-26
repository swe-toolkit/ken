---
id: RT-FS-OPEN-AN-EXISTING-FILE-TO-WRITE
title: "A program cannot open a file for writing without permission to create it. In a shared sticky folder Linux then refuses a file that may be written, so cp fails where GNU writes, and truncate -c can create the file it must not create"
status: merged
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [RT-FS-WRITE-OPEN-LEAST-MODE, RT-FS-METADATA-OF-AN-OPEN-FILE]
blocks: []
github: null
origin: "Adversary evt_wt1h9xwjd4pf, hunt of 67d5a525f; truncate.ken.md states the same gap. Steward-framed 2026-12-25."
---

# Open a file to write only if it is there

## Objective

A Ken program can open an existing file for writing. The open never creates a file,
and it succeeds wherever Linux lets the same process write that file.

## Fixed inputs (main `840cdc02c`)

- `ResourceOpenMode` has one way to write, `ResourceWriteCreate`, with three
  policies. The host adds `O_CREAT` to every one of them
  (`crates/ken-host/src/lib.rs`, two copies of the table).
- **`fs.protected_regular`**, 1 or 2 on common systems, makes Linux refuse `O_CREAT`
  on another user's file in a sticky folder that others may write to. The file's
  own mode may allow the write. Measured with a file of `nobody`, mode 666, in a
  folder of mode 1777: a plain open to write succeeds, one with `O_CREAT` gives
  `EACCES`.
- **`cp a shared/b`** therefore exits 1 where GNU writes the file, and `cp -f a
  shared/b` removes the file and makes a new one: the owner and the mode are lost,
  with exit 0 and no message. GNU keeps both. `to_existing_file` in
  `examples/cp/cp.ken.md` opens with `CreateOrKeep`. The Adversary's script shows
  it: `/workspaces/ken/tmp/adversary-scratch/cp-existing-file/run.sh KEN REPO`.
- **`truncate -c`** looks first and then opens with `CreateOrKeep`. If the file goes
  away in between, the tool creates it.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect): ruled, `evt_1a3kv51w90e7c`.** A constructor without fields,
  `ResourceOpenMode.ResourceWriteExisting`. It asks for `WRITE` alone, keeps the
  octets, and never waits: `O_WRONLY | O_NONBLOCK | O_NOFOLLOW | O_CLOEXEC`. A pipe
  without a reader gives `Other 6`. The ruling names the one flag table to make
  first, and the two places that the compiler does not point out.
- **AC-1.** In both lanes: an existing file is opened and keeps its octets, owner
  and mode. A missing one, and a link that leads nowhere, give `NotFound` and
  nothing is created. A directory, `f/`, and a pipe without a reader are refused as
  ruled.
- **AC-2.** A file of mode 200 can be opened, and one of mode 400 gives
  `PermissionDenied`, for a user who is not root. In the host: a grant with `WRITE`
  and without `CREATE` opens with the new mode and is refused `CreateOrKeep`.
- **AC-3.** The sticky folder is measured in both lanes with that script, and the
  handoff gives the result. It needs a second user, so it is no CI row.
- **AC-4.** `cp` writes to an existing file through the new open, with the answers
  as ruled: a file that has gone is made anew, one that is in use is reported and
  not removed. CI runs the tool under a filter that answers `EACCES` to every open
  with `O_CREAT`; `cp` and `cp -f` then write into the same inode, and owner and
  mode stay. The row is red with `CreateOrKeep`.
- **AC-5.** `truncate -c` uses the new open and needs no look first; its row runs
  under the same filter. The present length comes from the open file, with and
  without `-c`. The text drops the divergence.

## Stop

- The new open needs a second table of open modes in the host or the runtime.

Checks: 2 fired: both tables in `lib.rs` add `O_CREAT` for every write policy. 3
fired: `cp`, `truncate` and `kv_service` are the users of `CreateOrKeep` in
`examples/`; `kv_service` wants the creation.
