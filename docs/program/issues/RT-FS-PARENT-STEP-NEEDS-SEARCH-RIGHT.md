---
id: RT-FS-PARENT-STEP-NEEDS-SEARCH-RIGHT
title: "A .. in a link's text steps back without a look-up, so ken run reads l -> d/../f although d may not be searched, where the kernel answers Permission denied. Look .. up in its directory, as a last /. now is"
status: merged
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [RT-FS-CHANGE-MODE-OF-THE-ENTRY]
blocks: []
github: null
origin: "Architect evt_62jx8aeydeqwt, found while reviewing RT-FS-CHANGE-MODE-OF-THE-ENTRY. Steward-framed 2026-12-27."
---

# A step to the parent needs the right to search

## Objective

A path or a link that goes through a directory and back with `..` answers as the
kernel does when that directory may not be searched.

## Fixed inputs

- With `d` of mode 000 and a link `l -> d/../f`, GNU `tail l` says `Permission
  denied`, and `ken run` of `tail` prints the file. The same holds for a link `p ->
  d/..` and the operand `p/f` (Architect, on a compiler of `c4aa6d4f2`).
- The kernel looks `..` up in `d`. The walk (`walk_scoped_v1` in `ken-host`) steps
  back to the directory it already holds.
- Nothing outside the working directory is reached this way, and the file's own
  permissions still apply.
- **The repair the Architect names:** at `Step::Up`, call `own_entry` on the current
  directory before going back.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Rows in both lanes with a closed `d`, for a link `d/../f` and for a link
  `d/..` with a name after it: `Permission denied`. With `d` open, both read the
  file.
- **AC-2.** The rows of tools that go through `..` stay as they are, or change to
  GNU's answer; the handoff names each one that changes.
- **AC-3.** Without the look-up AC-1 is red. CI is green.

## Stop

- The look-up needs a new right in a program's `FS` declaration.

Checks: 7 fired: the sibling of the `/.` rule was run by the Architect and has the
same gap.
