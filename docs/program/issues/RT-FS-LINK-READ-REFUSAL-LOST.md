---
id: RT-FS-LINK-READ-REFUSAL-LOST
title: "When the system will not let the user read a link, the path walk takes the entry for no link and gives the wrong reason. rm -f then says nothing and exits 0. Keep the refusal"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-SYMLINK-UNREADABLE-LINK-DESCRIBED-AS-TARGET, APP-COREUTILS-RM]
blocks: []
github: null
origin: "Architect evt_14xww0sr874jy, while reviewing RT-SYMLINK-UNREADABLE-LINK-DESCRIBED-AS-TARGET at 26d7df64a, from the implementer's list in evt_7zmkf7y8yz0r0."
---

# A refused read of a link is a refusal

## Objective

An operation on a path that meets a link the user may not read answers
`PermissionDenied`, as Linux does, in both lanes.

## Fixed inputs

Run in `/proc` by an ordinary user, with the tools at `26d7df64a` under
`ken run` (Architect). GNU is 9.7.

| Command | Ken | GNU |
|---|---|---|
| `rm -f 1/cwd/x` | silent, **exit 0** | `Permission denied`, exit 1 |
| `rm 1/cwd/x`, `cat 1/cwd/x` | `Not a directory`, exit 1 | `Permission denied`, exit 1 |
| `wc -c 1/exe` | `Too many levels of symbolic links`, exit 1 | `Permission denied`, exit 1 |

- **Measured by the Architect with the system calls:** reading a held link gives
  `EACCES` for `/proc/1/exe`, `1/cwd` and `1/ns/net`. For an entry that is no link
  it gives `ENOENT`, with mode 000 as well.
- **Cause:** `HeldTreeV1::link` in `crates/ken-host/src/path_walk_v1.rs` ends
  `held_link_at(..).ok()?`, so every error reads as "no link". The walk then
  enters the link as a directory and gets `NotDirectory`.
- `rm -f` rightly passes over `NotDirectory`: nothing can be there. The tool is
  not at fault and does not change.
- No such link is known outside `/proc`.
- `LinkTreeV1` has three implementations: `HeldTreeV1`, the test tree in the same
  file, and `CaptureHost` in `crates/ken-interp/src/eval.rs`.

If a fixed input is false on the base, stop and report the mismatch.

## Deliverable

The Architect's repair (`evt_4ec97hdc6xx8n`, not built). `held_link_at` does two
things that can be refused: it holds the entry, then it reads the link. **Only a
refusal to read the link is passed on.** If holding is refused, the operation's
own open meets the same refusal and reports it.

- `held_link_at` returns `Ok(None)` where there is no link or it cannot be
  examined, and an error only when reading a held link answers `EACCES`.
- `LinkTreeV1::link` returns `Result<Option<LinkV1>, FileErrorCauseV1>`, and the
  walk passes the error on. `CaptureHost` and the test tree wrap their answers in
  `Ok`.
- `refuse_held_link_v1` stays, for a link put in place after the walk.
- In `rt_fs_write_open_least_mode.rs`, the comment on `refuse_to_hold_an_entry`
  says that the check for a FIFO is the only such open in a write. The walk makes
  one too. Correct it.

## Acceptance

- **AC-1.** In both lanes, `PermissionDenied` for: a read, a truncating write, an
  append, a removal and a metadata open that go through `1/cwd/`, and a read of
  `1/exe`. Each row first checks that it runs as an ordinary user and that
  process 1 belongs to somebody else. Names below the link are ones no system
  has, since a removal is among them.
- **AC-2.** `rm -f` on such a path prints GNU's message and exits 1, under
  `ken run`. `rm -f` on a missing file, and below an ordinary file, still says
  nothing and exits 0.
- **AC-3.** `file_metadata` and a `NoFollow` open on `1/exe` still describe the
  link. The rows of `rt_fs_follow_within_scope` stay as they are, except those
  whose stated reason this package corrects; name each one.
- **AC-4.** `rt_fs_write_open_least_mode` passes as a whole file.
- **AC-5.** Two mutations. Turn the error back into "no link": the AC-1 rows and
  the AC-2 row fail. Make `is_fifo_at` answer `false` where it is refused, in both
  lanes: `a_refused_check_for_a_fifo_is_the_answer` fails. CI is green.

## Stop

- An error other than that one reaches the walk's caller from `link`.
- A path in an ordinary directory changes its answer.

Checks: 2 fired: all three implementations of `link` were found by search at
`26d7df64a`. 4 fired: `rm`, `cat` and `wc` of GNU 9.7 were run on these paths.
