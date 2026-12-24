---
id: RT-FS-WRITE-WITHOUT-SECOND-DESCRIPTOR
title: "With one file descriptor free, write_file empties the file and then fails, and writing to a FIFO without a reader never returns. Write through the descriptor that is already open"
status: active
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [RT-FS-WRITE-OPEN-LEAST-MODE, RT-SYMLINK-LANE]
blocks: []
github: null
origin: "Adversary evt_3appc2f1mgs28 on ac3326e20; a regression of RT-FS-WRITE-OPEN-LEAST-MODE. Data loss, both lanes. Steward-framed 2026-12-24."
---

# Write through the descriptor that is open

## Objective

A failed `write_file` for lack of descriptors leaves the old contents, and no
whole-file write or append waits for a FIFO's reader, however few descriptors
are free.

## Fixed inputs (reported on `ac3326e20`, both lanes)

Programs and scripts:
`/workspaces/ken/tmp/adversary-scratch/write-one-descriptor-free/`.

| `CreateOrTruncate`, one descriptor free | `aa6c3ec65` | `ac3326e20` |
|---|---|---|
| existing file | EMFILE, contents kept | EMFILE, the file is empty |
| FIFO without a reader | an error at once | never returns |

- **Cause, file:** the open carries `O_TRUNC`. `write_new`
  (`crates/ken-host/src/lib.rs`) then duplicates the descriptor through
  `file`, and the duplicate fails after the file was emptied.
- **Cause, FIFO:** `is_fifo_at` needs the same duplicate. Its callers
  (`abi_v1.rs` twice, `ken-interp/src/eval.rs`) read every error as "not a
  FIFO", so the open that follows waits. Native `append_file` waited here
  before that landing too.
- **A terminal:** `write_file` on a pseudo-terminal delivers the octets and then
  answers `InvalidInput`, because `sync_all` gives `EINVAL`. Before, it refused
  without writing.

If a fixed input is false on the base, stop and report the mismatch.

## Deliverable

- `write_new`, `append` and `is_fifo_at` use the open descriptor itself and
  need no second one. `rustix` offers calls that borrow it. Move the other
  users of `file` and `try_clone` in `lib.rs` too where the change is the same.
- A caller of `is_fifo_at` goes on to the open only when the entry is missing.
  Any other error is the answer.
- **AC-0, ruled (`evt_3xx6wfr411hj4`):** `write_new` looks at the open
  descriptor first and answers `InvalidInput` unless it is a regular file,
  before it writes. A device has no contents to replace. The check for a FIFO
  before the open stays, because that open would wait.
- The `rustix` calls do what `File` did: retry on EINTR, go on after a short
  write, report a write of 0.
- `append_file` on a device and `ResourceWriteCreate` stay as they are.

## Acceptance

- **AC-1.** Both rows of the table, in both lanes, at every descriptor limit
  from "none free" to "three free": contents are kept or replaced whole, and
  every call returns. The row fails on the base.
- **AC-2.** In both lanes `write_file` answers `InvalidInput` on a terminal,
  whose other end has received nothing, on `/dev/full` and on `/dev/null`.
- **AC-3.** The rows of `rt_fs_write_open_least_mode` and the symbolic-link rows
  pass unchanged.
- **Mutations:** duplicate the descriptor again in `write_new`; read every
  error of `is_fifo_at` as "not a FIFO"; remove the regular-file check (the
  terminal and `/dev/full` rows; `/dev/null` stays green). Each reddens its
  row. CI is green.

## Stop

The repair needs a new right, or a second open of the same name.

Checks: 2 fired: the three callers of `is_fifo_at` and the nine duplications in
`lib.rs` were read on `0aaccf261`. 8 fired: a limit with two descriptors free
hides both defects, so AC-1 sweeps the limit.
