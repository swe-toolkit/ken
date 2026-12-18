---
id: RT-FS-AUTHORITY-ROOT-OPEN
title: "A path with no named component (empty, \".\", \"./\") is refused with InvalidInput by the parent-plus-leaf splitters, so a filesystem grant cannot open or stat its own root, and native and interpreted metadata on \".\" disagree. Resolve it to the root handle for read-only targets in both lanes"
status: ready
owner: runtime
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "APP-COREUTILS-LS stop evt_3jz25nj8dbtt4; Architect ruling evt_6sjfh712afe8x (spec gap, not a capability boundary). L1 runtime lane, Linux ABI program. Steward-framed 2026-12-18."
---

# Opening the authority root

## Objective

A path with no named component (empty, `.`, `./`, `././`) names the grant's
root. Metadata, read-only open and `FsOpenDirectory` on it return the root, and
both lanes give the same answer for every row.

## Settled inputs (Architect `evt_6sjfh712afe8x`, code read at `6cc0b1797`)

- ADR 0017 §3b: `scope.root` is a directory handle for the granted subtree,
  so the root is inside the grant. §1.14.1 states no root exclusion, and
  neither do 38-ffi-io, 62-authority or ADR 0017.
- The refusal comes from how paths are represented, not from an authority
  check:
  - Native lane: `crates/ken-host/src/abi_v1.rs:686`, in `components()`.
    `fs_open_directory` (:959) and `fs_metadata` (:942) reach it through
    `Self::parent`.
  - Interpreter lane: `crates/ken-interp/src/eval.rs:5673`, in
    `open_resource_at`.
- The interpreter already resolves the empty path to the root
  (`eval.rs:3906`, `fs_resolve`). So `file_metadata "."` returns KDirectory
  when interpreted, but InvalidInput natively (by code read).
- Contract (Spec owns the wording):
  - Read-only targets reopen the held root handle with `O_DIRECTORY`. No path
    component is resolved, so there is no new symlink exposure.
  - Create, remove and rename keep `InvalidInput`, consistent with the landed
    final-`.` rule (`c54824398`).
  - No new capability, right, host op or `ResourceKind`. `FsOpenDirectory`
    still requires `Enumerate` at `AUTH_PARTIAL`.

## Deliverable

The root-open arm in both lanes. Also a §1.14.1 sentence in
`spec/30-surface/38-ffi-io.md` stating rule 1 above. A spec-author drafts it on
the same candidate, and the conformance-validator reviews it.

## Acceptance

- **AC-1.** In both lanes:
  - metadata on `.` is KDirectory;
  - directory open on `""`, `.` and `./` lists the root's entries;
  - remove on `.` is InvalidInput.

  The native and interpreted outputs are equal for every row.
- **AC-2.** Restoring the leaf-required arm in either lane makes a named
  AC-1 row fail. Each passes again once restored.
- **AC-3.** CV approves the spec sentence. CI is green.

## Stop conditions

- The root handle cannot be reopened read-only without a new host op.
- A row needs a new right or a new authority level.

Restoring the LS no-operand row to byte-equality is a follow-on, outside this
WP.
