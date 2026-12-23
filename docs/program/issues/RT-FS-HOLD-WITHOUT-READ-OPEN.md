---
id: RT-FS-HOLD-WITHOUT-READ-OPEN
title: "change_mode, every parent directory and the startup root are opened for reading although Ken only needs to hold them. chmod hangs on a FIFO, a search-only directory is refused, and a program can die before main"
status: merged
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [RT-FS-METADATA-WITHOUT-READ-OPEN]
blocks: []
github: null
origin: "Adversary evt_5makpn0pn5gny (77d9926fa hunt), reproduced by the Steward 2026-12-22. Clients: a coreutils chmod, and du or ls below a search-only directory. Same mechanism as RT-FS-METADATA-WITHOUT-READ-OPEN. Steward-framed 2026-12-22."
---

# Hold a path without opening it for reading

## Objective

`change_mode`, the walk through parent directories, and the startup root need
only the permissions the host needs for the same act. Both lanes agree.

## Fixed inputs (main `77d9926fa`)

Measured with `ken run`, as an unprivileged user, on entries the user owns
(`/workspaces/ken/tmp/fs-hold-probe/`):

| Case | Host | Ken |
|---|---|---|
| `change_mode` 644, FIFO with no writer | mode 644 | never returns |
| `change_mode` 644, file of mode 000 | mode 644 | `PermissionDenied` |
| `change_mode` 644, directory of mode 311 | mode 644 | `PermissionDenied` |
| `file_metadata` or `change_mode` on `d/f`, `d` of mode 311 | works | `PermissionDenied` |
| `file_metadata` on missing `d/none` | not found | `PermissionDenied` |
| absolute declared root, working directory of mode 311 | runs | panics at `eval.rs:3656`, exit 101 |

- **Reported, not rerun by the Steward:** the native lane gives the same
  answers, and on the last row exits 1 with no output.
- **Cause.** Native: `fs_change_mode` opens its target with
  `OpenRequest::Read`; `walk` opens each parent with
  `OpenRequest::ReadDirectory`; `open_root` uses `File::open`. The interpreter
  has its own copies in `eval.rs`.
- **Available.** `OpenRequest::Metadata` and `MetadataDirectory` already open
  with `O_PATH | O_NOFOLLOW`. An `O_PATH` descriptor cannot be given to
  `fchmod`, so `change_mode` needs another call.
- **Law.** ADR 0019 section 1: `CHANGE_MODE` is its own right. ADR 0017
  section 3b step 4 defines the walk as `openat2(RESOLVE_BENEATH |
  RESOLVE_NO_SYMLINKS)` with the per-component open as fallback, and `openat2`
  needs only search permission on parents.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

`crates/ken-host`, the matching paths in `crates/ken-interp/src/eval.rs`, their
tests, and the sentences in ADR 0017 or spec 38 that become false. Confinement
does not change: no symlink is followed that was refused before, and a race
between check and use is no wider.

## Acceptance

- **AC-0 (Architect).** Rules how the mode is set on a held entry, on this
  kernel and on older ones, and what a startup root that cannot be opened
  does. That must not be a panic or a silent exit.
- **AC-1.** Every row above gives the host's answer in both lanes, each run
  under a deadline. Listing a directory of mode 311 is still
  `PermissionDenied`, and so is changing the mode of another user's file.
- **AC-2.** `change_mode` on a symlink, and on a path through one, answers as
  it did before, in both lanes. A mutant that drops the no-follow flag from the
  new call reddens it.
- **AC-3.** CI is green.

## Stop

Hand back if a row needs a wider right, if confinement would weaken, or if the
new call needs an unsafe block outside `ken-host`.

Checks: 7 fired: the six rows are the report's own cases, all of them rerun
here with the results above. 8 fired: a repair that only adds a nonblocking
flag ends the FIFO hang and still fails the mode 000 row. 3 fired: the open
sites named are those in the native host and the interpreter; writes, creates,
removes and renames below a mode 311 directory use the same walk and were not
run.
