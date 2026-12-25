---
id: RT-FS-OPEN-AN-EXISTING-FILE-TO-WRITE
title: "A program cannot open a file for writing without permission to create it. In a shared sticky folder Linux then refuses a file that may be written, so cp fails where GNU writes, and truncate -c can create the file it must not create"
status: ready
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-FS-WRITE-OPEN-LEAST-MODE]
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

- **AC-0 (Architect), before code.** The form of the new open: one constructor
  beside `ResourceWriteCreate`, or another shape. Which rights it asks for: a
  capability that may write but not create should be enough. Whether it empties the
  file, or the program sets the length itself afterwards. What it does with a pipe
  that has no reader. The sentence in `38-ffi-io.md` and the seed go to the spec
  enclave.
- **AC-1.** In both lanes: an existing file is opened and keeps its octets, owner
  and mode; a missing one gives `NotFound` and is not created; a directory and a
  link give what the other write opens give.
- **AC-2.** A file of mode 200 can be opened, and one of mode 400 gives
  `PermissionDenied`, for a user who is not root.
- **AC-3.** The sticky folder is measured in both lanes with that script,
  and the handoff gives the result. It needs a second user, so it is no CI row. The
  CI row checks the open flags instead: it reddens when `O_CREAT` is added.
- **AC-4.** `cp` writes to an existing file through the new open. Under `-f` it
  removes nothing when that open succeeds, and still replaces a file that cannot be
  opened to write. A row for each; the first is red with `CreateOrKeep`.
- **AC-5.** `truncate -c` uses the new open, if the tool is on `main` by then. A
  row takes the file away between the look and the open, without timing, and finds
  nothing created. Its text drops the divergence.

## Stop

- The new open needs a second table of open modes in the host or the runtime.

Checks: 2 fired: both tables in `lib.rs` add `O_CREAT` for every write policy. 3
fired: `cp`, `truncate` and `kv_service` are the users of `CreateOrKeep` in
`examples/`; `kv_service` wants the creation.
