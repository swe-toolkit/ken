---
id: RT-FS-METADATA-OWNER-BLOCKS-KIND
title: "FileMetadata has no owner, group or allocated size, and calls a FIFO, a socket and a device all KOther, although the statx reply already holds each. ls -l, stat and du without --apparent-size cannot be written. Carry them"
status: merged
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [RT-FS-HOLD-WITHOUT-READ-OPEN, RT-HOST-EPERM-IDENTITY]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils tools are also a search for weaknesses in the language or compiler; cycle 6, filesystem slot. Found while framing examples/stat; du and ls state the same gap. Steward-framed 2026-12-22."
---

# The rest of the statx reply

## Objective

A Ken program reads a file's owner, group, allocated size and exact kind from
the `file_metadata` it already calls. `stat`, `ls -l` and plain `du` then need
no further host work.

## Fixed inputs (main `a4b085a37`)

- `FileMetadata` has eleven fields (spec 38 §1.12). It omits `stx_uid`,
  `stx_gid`, `stx_blocks`, `stx_blksize` and, for a device, `stx_rdev_major`
  and `stx_rdev_minor`. No file under `crates/` or `spec/` names the first
  four.
- One `statx` call fills the record (`crates/ken-host/src/lib.rs:243-284`).
  Its reply already holds these fields, so no new host operation or call is
  needed.
- `FileKind` is `KFile | KDirectory | KSymlink | KOther`
  (`crates/ken-elaborator/src/prelude.rs:1156`). It is shared with `DirEntry`,
  and spec 38 fixes a FIFO as `KOther`.
- `MkFileMetadata` or `KOther` appears in three tools on main (`mkdir`,
  `tree_mirror`, `kv_service`) and in `ken-host`, `ken-interp`,
  `ken-runtime`, `ken-verify`, `ken-elaborator`, the CLI fixtures, spec 30,
  38, 39 and 91, and three conformance files.
- The last time the record grew, the frame was ABI-S4, and spec 38 says it
  "grows in place".

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

**AC-0, to the Architect before code:** the shape. Two questions decide it.

1. Do the new fields extend `MkFileMetadata` in place, or does the record gain
   named readers so that the next growth breaks no client? Every positional
   match breaks once either way.
2. Does `FileKind` gain FIFO, socket, block and character device, and what
   does `readDirectoryBatch` then report for each?

Then the host, both executors, spec 38, the seeds and the clients.

## Acceptance

- **AC-1.** For a regular file, a directory, a symbolic link, a FIFO and a
  Unix socket, uid, gid, blocks, block size and kind equal the output of GNU
  `stat -c '%u %g %b %o %F'`, in `ken run` and in a native build. The file has
  a hole, so its blocks and its size disagree.
- **AC-2.** A cleared mask bit gives `None` for its field, and never a zero.
  The preferred I/O size has no bit and is always supplied. The special-file
  device numbers are `Some` exactly for block and character devices.
- **AC-3.** Every landed client passes its test. CI is green.
- **Mutation.** Exchanging uid and gid reddens AC-1. The fixture therefore
  needs a file whose two numbers differ; a unit row on a made-up reply is
  enough if the test user has only equal ones.

## Stop

- A value needs a second host call, or a name lookup. User and group names
  are out of scope.

Checks: 3 fired: grepped `catalog/`, `examples/`, `crates/`, `conformance/`
and `spec/` for both names; the list above is the result. 8 fired: uid and gid
are equal for this host's test user, so AC-1 alone would not notice an
exchange.
