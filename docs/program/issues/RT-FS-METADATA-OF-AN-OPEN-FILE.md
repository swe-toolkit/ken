---
id: RT-FS-METADATA-OF-AN-OPEN-FILE
title: "A program cannot ask a file that it has open to read or write for its mode or identity: resourceMetadata answers RightNotHeld. cp and split look at the name again instead, and another process can change the name in between"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [APP-COREUTILS-CP, RT-FS-WALK-HOLDS-EVERY-DIRECTORY]
blocks: []
github: null
origin: "ergo-implementer evt_652ap8a40xbfk, APP-COREUTILS-CP; the same finding stands in split.ken.md. Steward-framed 2026-12-25."
---

# An open file says which file it is

## Objective

`resourceMetadata` describes a file that was opened to read or to write, so that
a tool checks the very file it holds and not whatever has the name now.

## Fixed inputs

- `FsOpenModeV1::required_right` (`crates/ken-host/src/effect_v1.rs`) gives a
  handle the right `READ`, `METADATA`, or `WRITE` with `CREATE`, by the mode of
  the open. `resourceMetadata` asks for `METADATA`, so it works on the second
  kind only.
- Linux lets a process describe any descriptor it holds.
- **`cp`** creates a file, sets its mode by name, and looks at the name again.
  If another process puts a second file under the name in between, the second
  one gets the mode, and the contents go into the first, which others may read.
- **`split`** looks the inode of its input up by name, for the same reason.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Ruled `evt_6xxmf7b9mckqa`: the handle keeps
  the metadata right if the grant has it. The question was whether the open adds
  the metadata right to the handle, and what happens when the capability itself
  does not hold that right. A handle must not say more than `file_metadata` on
  the same path could. The spec sentence that goes with it (`38-ffi-io.md`) goes
  to the spec enclave.
- **AC-1.** In both lanes, a file opened to read and one opened to write give
  the same record as `file_metadata` on the path. Where the open follows a final
  link, the record is that of a `ResourceMetadata` open of the path, since
  `file_metadata` describes the link.
- **AC-2.** After the name has been given to another file, the handle still
  describes the file it holds. The row makes the swap itself, without timing.
- **AC-3.** A capability without the metadata right still gets a refusal. A
  closed handle still answers `Closed`.
- **AC-4.** `cp` compares the identity and the mode of the file it writes with
  those of the file it created, before the first octet, and stops with a message
  when they differ. A row reddens when that comparison is removed. `split` uses
  the handle too. Both texts say what remains open. The sentence in
  `truncate.ken.md` that a file open for writing does not tell its length is
  corrected.

## Stop

- The right cannot be given without letting a read-only grant describe a path it
  could not describe before.

Checks: 3 fired: `cp` and `split` are the two tools whose text names the
refusal. 4 fired: the implementer got `RightNotHeld` from the landed host.
