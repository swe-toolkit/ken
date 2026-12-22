---
id: RT-FS-METADATA-WITHOUT-READ-OPEN
title: "file_metadata opens its target for reading, so it hangs forever on a FIFO and refuses an unreadable file and every symlink. Stat the entry without a read open, in both lanes"
status: ready
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [RT-FS-AUTHORITY-ROOT-OPEN]
blocks: [APP-COREUTILS-DU]
github: null
origin: "Found framing the du client (operator 2026-12-18, coreutils cycle 4 filesystem slot; 2026-12-11, verified coreutils). Steward measured it on main 8cb945e03 with the landed ls. Foundation ring, idle until READ-RANGE lands. Steward-framed 2026-12-22."
---

# File metadata without a read open

## Objective

`file_metadata` returns the metadata of any entry the grant reaches,
without opening the entry for reading, in the interpreter and native
lanes alike. `ls FIFO` ends.

## Fixed inputs (main `8cb945e03`; rows measured interpreted, native by code read)

- `ken run examples/ls/ls.ken.md -- t/fifo`, where `t/fifo` is a FIFO with
  no writer, does not end (killed at 40 s). A program that only calls
  `file_metadata` on it does not end either (30 s). GNU `ls` prints the
  name.
- `file_metadata` on a mode-000 regular file returns `PermissionDenied`.
  `stat` needs no permission on the file itself, and GNU reports its size.
- `file_metadata` on a symlink returns `CapabilityDenied`, whether the
  link stays inside the scope, leaves it or dangles. So
  `FileKind.KSymlink` never comes back from `file_metadata`, only from
  a directory entry, and no program can read a link's own length.
- **Cause.** Both lanes open the target with `O_RDONLY | O_NOFOLLOW` and
  then call `statx` on the descriptor: native `fs_metadata`
  (`crates/ken-host/src/abi_v1.rs:948`), interpreter `fs_resolve`
  (`crates/ken-interp/src/eval.rs:3948`) through `open_at`
  (`crates/ken-host/src/lib.rs:316`). `probe_directory_at` (`lib.rs:346`)
  already uses `O_PATH`, which neither blocks nor needs read permission.
- `RT-FS-AUTHORITY-ROOT-OPEN` `60ea09a4d` is approved, not landed, and
  edits the same functions. Build on that commit.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Deliverable

A metadata open that uses `O_PATH | O_NOFOLLOW`, in both lanes.
Native `walk` refuses a symlink first, in `reject_symlink`
(`abi_v1.rs:731`); the interpreter's refusal is the open's `ELOOP`. Both
need the decision below.

**AC-0, ruled `evt_3m3h328pzy6h6`: a final symlink reports itself as
`KSymlink`; `link/` and earlier symlinks stay refused; a resource opened with
`FsOpenModeV1::Metadata` takes the same rule.** The question was: under
`NoFollow`, does a final component that is a symlink return the link's own
metadata, or stay `CapabilityDenied`? ADR 0017 section 3b, step 4 says a
symlink component is `SymlinkDenied`. Reporting the link itself follows
nothing and gives `KSymlink` a producer, and `du` needs it. Any earlier
symlink component stays refused in either case. The ruling also says whether
opening a resource with `FsOpenModeV1::Metadata` takes the same open.

The spec-author adds the ruled sentence to `spec/30-surface/38-ffi-io.md`
at the `file_metadata` paragraph, on the same candidate, and corrects the
last sentence of section 2 in `spec/50-stdlib/91-apparent-usage.md` once
that chapter is on the base: it says `file_metadata` follows a symlink,
which is false.

Not in scope: reading a FIFO's contents, which may block; a new host
operation, right or capability.

## Acceptance

- **AC-1.** In both lanes, `file_metadata` returns `KOther` for a FIFO
  under a finite child deadline, `KFile` and the exact size for a mode-000
  file, and the ruled answer for an inside, an outside and a dangling
  symlink. Native and interpreted answers are equal for every row. A
  symlink in a non-final component stays `CapabilityDenied`.
- **AC-2.** The `ls` tests gain a FIFO operand row, byte-equal to GNU.
- **AC-3.** Restoring the read open in either lane fails that lane's FIFO
  row at its deadline and its mode-000 row by value. The mode-000 rows
  must not pass by running as root: assert first that a plain read of the
  file is refused. CI is green.

## Stop conditions

- `statx` on an `O_PATH` descriptor lacks a field `FileMetadata` needs.
- The ruling needs a new right, host operation or change to `SymlinkPolicy`.

Checks: 2 fired: the refusal of a symlink sits on the open's `ELOOP` in the
interpreter and on `reject_symlink` in native. 3 fired: landed callers of
`file_metadata` are `ls`, `mkdir`, `tree_mirror` and `kv_service`;
`mkdir -p` and `tree_mirror` match on `KSymlink`, so AC-0 must name what
each does if the case becomes reachable. 8 fired: the read open gives a
timeout on the FIFO row and `PermissionDenied` on the mode-000 row.
