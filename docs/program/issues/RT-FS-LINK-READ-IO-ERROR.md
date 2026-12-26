---
id: RT-FS-LINK-READ-IO-ERROR
title: "A link whose text cannot be read because of an I/O error counts as no link, so rm -f says nothing and exits 0 while the file is still there"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-FS-LINK-READ-REFUSAL-LOST]
blocks: []
github: null
origin: "Adversary evt_19gdxtqpk1e01, hunt of 7227eb3d7. Steward-framed 2026-12-25."
---

# Every failed read of a link is an error

## Objective

When the text of a link on the way cannot be read, the operation answers with that
error, whichever error it is, in both lanes.

## Fixed inputs (`7227eb3d7`; Adversary, `ken run`)

- `held_link_at` (`crates/ken-host/src/lib.rs`) passes on `EACCES` only. Any other
  error of `readlinkat` becomes `Ok(None)`, "no link". The walk then enters the link
  as a directory and gets `NotDirectory`, which `rm -f` rightly passes over.
- `ld` links to `d`, `d/x` exists, and the first read of the link is made to fail:

| Command | Error | Ken | GNU 9.7 |
|---|---|---|---|
| `rm -f ld/x` | `EIO` | silent, exit 0, `d/x` stays | `Input/output error`, exit 1 |
| `rm -f ld/x` | `ENOMEM` | silent, exit 0, `d/x` stays | not run |
| `test -e ld/x` | `EIO` | exit 1, a plain "no" | not run |
| `cat lx` (to `d/x`) | `EIO` | `Too many levels of symbolic links` | not run |

- For an entry that is no link the kernel answers `ENOENT`, with mode 000 as well
  (Architect, `evt_4ec97hdc6xx8n`). So that one error means "no link".
- The package before this one stopped at any error but `EACCES`. That stop was the
  Steward's and is lifted here.
- Repro: `/workspaces/ken/tmp/adversary-scratch/link-read-eio/run.sh`. The native
  lane has the same walk and was not run.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0: ruled** in `evt_6h8j2ypyr44xg`. The fixed input on `ENOENT` holds in one
  direction only: a held link can answer it too. So the held object is asked whether
  it is a link, and every failure to find out is an error, the hold's included.
- **AC-1.** In both lanes, a read, a removal and a metadata open below a link whose
  text gives `EIO` answer with that error. The row makes the read fail inside the
  test build, without `strace`.
- **AC-2.** An ordinary file, a directory and a mode-000 entry are still no links.
  The rows of `RT-FS-LINK-READ-REFUSAL-LOST` pass unchanged.
- **AC-3.** The comment on `held_link_at` says what the code does. The handoff states
  the four commands of the table, run by the Adversary's script.
- **AC-4.** Mutation: pass on `EACCES` only; the AC-1 rows fail. CI is green.
- **AC-5.** `remove_directory_tree` answers with the error of its look at the entry,
  whichever it is, and removes nothing. Today only `ENOTDIR` stops it, and
  `remove_dir_all` may remove a link and report success. A row, and a mutation that
  lets only `ENOTDIR` stop it.

## Stop

- A path without a failing read changes its answer.

Checks: 2 fired: `held_link_at` has one caller, the walk, and its last arm drops the
error at `0612bdb83`. 3 fired: `docs/program/issues/` has no other node for it.
