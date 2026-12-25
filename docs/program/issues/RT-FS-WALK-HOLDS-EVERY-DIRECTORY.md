---
id: RT-FS-WALK-HOLDS-EVERY-DIRECTORY
title: "A file 1,100 directories down can no longer be opened under the usual limit of 1,024 descriptors. The new path walk keeps every directory on the way open until it ends. Regression"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-SYMLINK-LANE]
blocks: []
github: null
origin: "Adversary evt_28ca443dws8eh, finding 1, on 72dba250f. Reproduced by the Steward 2026-12-25."
---

# A path walk that needs few descriptors

## Objective

The number of descriptors that opening a path needs does not grow with the number
of directories in the path.

## Fixed inputs

`/workspaces/ken/tmp/adversary-scratch/link-walk-holds-parents/run.sh KEN LIB.a
[DEPTH] [LIMIT]` reads one file 1,100 directories down with a limit of 1,024:

| | `5ae3c283a` | main `72dba250f` | GNU `cat` |
|---|---|---|---|
| native `read_bytes` | reads it | `Other` | reads it |
| `ken run` of `wc -c PATH` | exit 0 | `Too many open files` | |
| `ken run` of `read_bytes` | `Other` | `Other` | |

- `walk_scoped_v1` (`crates/ken-host/src/path_walk_v1.rs`) pushes each directory
  it enters on `held`, and drops them when it ends. It needs them only to go back
  for a `..` in a link's text.
- Under `NoFollow` no link is followed, so no `..` can occur, and it holds them
  all the same.
- The one walk serves native code, both opens of the interpreter and `CaptureHost`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** For `FollowWithinScope`: how the walk goes
  back over a `..` without every parent open, and what it does if a directory was
  moved in between. It must never leave the root and never open a name again
  without the check that it is no link.
- **AC-1.** Both programs read the file at depth 1,100 under a limit of 64
  descriptors, in both lanes. A link whose text goes up and down again near the
  bottom of that path is followed too.
- **AC-2.** Every row of `rt_fs_follow_within_scope` passes unchanged.
- **AC-3.** Mutation: hold every directory again; AC-1 reddens in both lanes. CI is
  green.

## Stop

- Following a link at that depth needs either a descriptor for each directory or
  a second lookup by name that the Architect finds unsafe. Then repair `NoFollow`
  alone and report what is left.

Checks: 2 fired: one walk serves all four callers. 8 fired: the same script reads
the file on the older compiler, so the depth itself is not the cause.
