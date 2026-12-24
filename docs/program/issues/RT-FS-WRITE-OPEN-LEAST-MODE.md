---
id: RT-FS-WRITE-OPEN-LEAST-MODE
title: "append_file under ken run can overwrite what another process appended, and write_file asks for read permission it does not need. Open a file for writing with only the mode the operation needs"
status: merged
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [RT-FS-METADATA-OWNER-BLOCKS-KIND]
blocks: []
github: null
origin: "Adversary evt_3bczk84mmh6f4 (ebd266075 hunt); the interpreter rows reproduced by the Steward 2026-12-23. The write side of RT-FS-HOLD-WITHOUT-READ-OPEN. Client: tee -a. Steward-framed 2026-12-23."
---

# Open a file for writing with the mode the operation needs

## Objective

`append_file` is a real append in both lanes, and `append_file` and
`write_file` need only the permissions the host needs for the same act.

## Fixed inputs (main `2e17ec01c`)

Run as an unprivileged user on files the user owns
(`/workspaces/ken/tmp/fs-write-open-probe/`):

| Call, existing entry | Host | `ken run` | Native (reported) |
|---|---|---|---|
| `append_file`, another process appends meanwhile | both kept | the other's octets overwritten, success reported | both kept |
| `append_file`, file of mode 200 | works | `PermissionDenied` | works |
| `write_file` `CreateOrTruncate`, mode 200 | works | `PermissionDenied` | `PermissionDenied` |
| `write_file` `CreateNew`, mode 400, 200 or 000 | `EEXIST` | `PermissionDenied` | `PermissionDenied` |
| `write_file` `CreateNew`, directory | `EEXIST` | `IsDirectory` | `IsDirectory` |

- **Cause, interpreter:** `fs_resolve` opens every existing leaf to be written
  with `HostOpenRequest::ReadWrite` (`eval.rs:4085`), before it knows which
  operation follows. `ken_host::append` then seeks to the end and writes.
- **Cause, native:** `fs_write_file` tries `ReadWrite` first for all three
  policies (`abi_v1.rs:982`). `fs_append_file` already uses `AppendOrCreate`,
  which sets `O_APPEND`.
- **Promised:** `examples/tee/tee.ken.md` calls `append_file` "a real append,
  so another writer's lines survive".
- `CreateOrKeep` on an existing file of mode 400, 200 or 000 is
  `PermissionDenied` in `ken run`, although nothing is read or written.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

**AC-0, one short question to the Architect before code:** what does
`CreateOrKeep` need from an existing file, and what do `CreateNew` and the
others answer for a symbolic link under `NoFollow`? The default is that an
existing file is kept without opening it, and that a link is refused exactly
as today.

Then the repair in `crates/ken-host` and `crates/ken-interp/src/eval.rs`, with
rows in both lanes, and any sentence in spec 38 that becomes false.

## Acceptance

- **AC-1.** Each row above gives the host's answer in both lanes. The first
  row is deterministic: a second writer appends between Ken's open and its
  write. It fails on the base in the interpreter lane.
- **AC-2.** Confinement is unchanged: a link as the last component, a path
  through one, and a write through `x/` answer as before in both lanes.
- **AC-3.** `CreateOrTruncate` still replaces the contents of a file of mode
  644, and an existing file under `CreateNew` or `CreateOrKeep` keeps its
  contents. `tee`'s tests pass, and CI is green.
- **Mutation.** Dropping `O_APPEND` from the append open reddens the first row
  and leaves the mode 200 row green.

## Stop

- A row needs a wider right, or a file is truncated before the walk has
  refused a link.

Checks: 2 fired: grepped both lanes for `ReadWrite`; the two sites above serve
these operations, and the resource open at `eval.rs:5879` has its own modes. 8
fired: a repair that only widens the mode fixes the second row and still loses
data in the first, so both are required.
