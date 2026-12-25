---
id: RT-SYMLINK-UNREADABLE-LINK-DESCRIBED-AS-TARGET
title: "A metadata open that should follow a link describes the link itself when the user may not read it, so test -e says yes where GNU says no. Refuse it with PermissionDenied"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-SYMLINK-LANE, APP-COREUTILS-TEST]
blocks: []
github: null
origin: "Architect evt_1ffmk33ds9d8r, review of APP-COREUTILS-TEST at a6ea67d15. Steward-framed 2026-12-24."
---

# A link that cannot be read is not its target

## Objective

A metadata open under `FollowWithinScope` describes the target of a link, or
fails. It never describes the link as if it were the target.

## Fixed inputs

- `spec/30-surface/38-ffi-io.md`: such an open under `FollowWithinScope` opens
  the target.
- Measured with `test` and the working directory in `/proc`, as an ordinary
  user. Linux does not let that user read these links.

| in `/proc` | tool | GNU 9.7 |
|---|---|---|
| `-e 1/exe`; `cwd`, `root` and `ns/net` the same | 0 | 1 |
| `1/exe -nt none`, `1/exe -ef 1/exe` | 0 | 1 |

- The walk takes "cannot be examined" as "is no link". The open then holds the
  link itself.
- Nothing outside the grant is opened, so it is a wrong answer and no escape.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- After a metadata open under `FollowWithinScope`, a result that is itself a
  symbolic link is refused with `PermissionDenied`, in both lanes:
  `open_resource_at` in `crates/ken-interp/src/eval.rs`, and the caller of
  `Self::target(.., OpenDescribe)` in `crates/ken-host/src/abi_v1.rs`.
- The comment on `LinkTreeV1::link` that `None` is safe is corrected.

## Acceptance

- **AC-1.** A row in each lane opens such a link and gets `PermissionDenied`, with
  a readable link as the control, which gives its target. The row says what it
  needs from the test host, and does not pass silently where that is missing.
- **AC-2.** `file_metadata`, which describes the link itself, still does so for the
  same path.
- **AC-3.** Every other caller of the walk that reads "cannot be examined" as "no
  link" is listed, with what it does for such a link.
- **AC-4.** Mutation in each lane: drop the refusal; the row reddens. CI is green.

## Stop

- An open that works today on an ordinary file system is refused.

Checks: 2 fired: the Architect followed every path from the metadata open to the
answer. 7 fired: `1/exe` was run on the tool and on GNU, alone and under `!`.
