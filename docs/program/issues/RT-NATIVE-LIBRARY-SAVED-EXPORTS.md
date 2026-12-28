---
id: RT-NATIVE-LIBRARY-SAVED-EXPORTS
title: "The library build writes a companion that spec 49 no longer accepts: it has no digest of a saved export, and no saved-export files stand beside the archive, so no program can check what it calls"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-LIBRARY-EMIT, SPEC-SAVED-EXPORT-FORMAT, KERNEL-RECHECK-SAVED-EXPORT]
blocks: [LANG-NATIVE-LIBRARY-CHECKED-IMPORT]
github: null
origin: "AC-0 of LANG-NATIVE-LIBRARY-CHECKED-IMPORT, evt_8mepjctfbtxf section 6, first piece. The emitter was written to the older text of spec 49. Steward-framed 2026-12-28."
---

# A library comes with what its user needs to check it

## Objective

A library build writes one saved-export file for each export beside the archive and
the companion, and the companion binds each file by its digest.

## Fixed inputs

- **The contract:** `spec/40-runtime/49-library-artifact-contract.md` §2, the table
  row "Export table", §2.1 (`saved_export_digest`: SHA-256 of every octet of the
  file), and §2.2 step 3 (the 32 raw bytes stand last in each export entry).
- **The writer and the digest exist:** `write_saved_export` and
  `saved_export_digest` in `crates/ken-elaborator/src/saved_export.rs`.
- **Measured** (`/workspaces/ken/tmp/libimport/`): four exports of a ten-line
  library give files of 1,450 to 3,376 octets, each read and admitted in 16 to 19 ms
  in a debug build.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** For a library with two exports, one of which calls a helper, each file is
  read by `read_saved_export` with the digest that the companion holds. Its root is
  the export's own symbol.
- **AC-2.** The companion's own digest covers the new field: a changed octet in it
  gives another `companion_hash`. A test computes the entry from the text of §2.2 by
  hand, not with the emitter's encoder.
- **AC-3.** Two builds of the same source give the same octets in every file.
- **AC-4.** An export that cannot be saved refuses the whole build with its name, and
  no archive, companion or file is left behind.
- **Mutation.** The digest taken over the root only, and a file left out, each turn a
  row red. CI is green.

## Not in this package

The pin of the archive's identity, the list of the names a library may import, and
how the provider's package travels. They wait for the Architect's ruling in the
thread of `LANG-NATIVE-LIBRARY-CHECKED-IMPORT`.

## Stop

- The text of §2 or §2.2 cannot be met without a change of `/spec` or the kernel.

Checks: 4 fired: the writer, the digest and the emitter are in the tree of
`a8f3a7b2c`.
