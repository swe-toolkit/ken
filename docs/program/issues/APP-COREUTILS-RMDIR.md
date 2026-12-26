---
id: APP-COREUTILS-RMDIR
title: "The rmdir client: remove empty directories, and with -p their parents, as GNU rmdir 9.7 does"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-MKDIR, CAT-PROCESS-ENVIRONMENT-LOOKUP]
blocks: []
github: null
origin: "Cycle 12, filesystem slot (operator 2026-12-18). Steward-framed 2026-12-26; GNU 9.7 measured the same day."
---

# The rmdir client

## Objective

A new tool, `examples/rmdir/rmdir.ken.md`, literate as `examples/mkdir/mkdir.ken.md`
is. With `LC_ALL=C`, `rmdir [-pv]... [--] DIRECTORY...` removes what GNU `rmdir`
9.7 removes, writes what it writes, and exits as it does.

## Fixed inputs

- **`remove_directory`** of `Capability.Filesystem.Authority` removes one directory
  and refuses one that is not empty. `mkdir` and `rm` have the message, quoting and
  `POSIXLY_CORRECT` code to follow.
- **GNU's answers** to 38 commands are in
  `/workspaces/ken/tmp/stw-rmdir-gnu.xMxM/out.txt`; `p.sh` beside it made them.
- **Two message texts.** The operand gives `failed to remove 'a'`; a parent, under
  `-p`, gives `failed to remove directory 'a'`.
- **`-p` works on the text.** After `a//b/c///` it tries `a//b`, then `a`. After
  `./a/b` it tries `./a`, then `.`, which fails with `Invalid argument`. It stops at
  the first failure and exits 1.
- **`-v`** writes `rmdir: removing directory, 'a'` to stdout before each try, also
  before one that fails. When stdout fails, the directories are removed all the
  same, and one `write error` follows with exit 1.
- **Last component:** `a/.` and `.` give `Invalid argument`, `a/..` gives `Directory
  not empty`, and a link with a final slash, `l/`, gives `Symbolic link not
  followed`. None of them removes anything. Ken's host drops a final `/.`, so
  `remove_directory` on `a/.` may remove `a`: ask the text first.

If a fixed input is false on the landed base, stop and report the mismatch.

## Accepted divergences, each with its own row

- Long options are refused as `mkdir` refuses them, with exit 1. This includes
  `--ignore-fail-on-non-empty`.
- What `mkdir` states for a path that its host refuses, such as a component `..` or
  a path outside the start directory, where it applies here.
- The standing list of divergences (`evt_3bjbtwcp2k4n4`) applies.

## Acceptance

- **AC-1.** Rows against GNU in the interpreter for each command in that file that is
  not a stated divergence: stdout, stderr, exit, and what is left in the folder.
- **AC-2.** Mutations, each red in a named row: go on to the parents after a failure;
  use the operand's message for a parent; pass `a/.` on to the host; write the `-v`
  line only after success.
- **AC-3.** The native clause: the handoff and the tool's text give the first answer
  of `ken native-build`: its first refusal, or that it builds, or after how long it
  was stopped. CI is green.

## Safety

`-p` with an absolute path climbs out of the test's folder and tries each folder
above it. Give `-p` relative operands only, in a folder that the test made and that
holds one more file, so that the climb ends there.

## Stop

- The tool removes a directory that GNU keeps.

Checks: 3 fired: no other node or example names `rmdir`. 4 fired:
`remove_directory` is exported by the package, and `rm` calls it. 8 fired: for each
mutation the file has a command where GNU's answer differs.
