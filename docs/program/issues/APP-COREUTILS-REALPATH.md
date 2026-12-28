---
id: APP-COREUTILS-REALPATH
title: "The coreutils realpath tool does not exist: print a path without links, without . and .., and relative to a directory"
status: merged
owner: ergo
size: M
tier: T2
gate: qa
depends_on: [RT-FS-TEXT-OF-A-LINK]
blocks: [APP-COREUTILS-READLINK, APP-COREUTILS-REALPATH-DOT-AFTER-A-MISSING-NAME]
github: null
origin: "Filesystem slot (operator 2026-12-18), after dd, which took cycle 13. Steward-framed 2026-12-27; GNU 9.7 measured the same day."
---

# The realpath client

## Objective

A new tool, `examples/realpath/realpath.ken.md`, literate as
`examples/pwd/pwd.ken.md` is. With `LC_ALL=C`, `realpath [OPTION]... FILE...`
writes what GNU `realpath` 9.7 writes and exits as it does, or refuses in the one
case below.

## Fixed inputs

- **GNU's answers:** `/workspaces/ken/tmp/stw-realpath-gnu.SIWb/out.txt`, made by
  `measure.sh` beside it in a new folder that the text calls `W`; NUL is printed as
  `@`. The options: `-e`, `-m`, `-L`, `-P`, `-q`, `-s`, `-z`,
  `--relative-to`, `--relative-base`, and their long names, which may be cut short.
- **What the rows show, and is easy to miss:**
  - Without an option, only the last name may be missing. With `-e` none may, with
    `-m` any may, and then a file in the middle of a path is no error either.
  - `-s` does not follow links, yet a last name that is a link in a loop is an error.
  - The last one of `-e` and `-m` holds, and the last one of `-L`, `-P` and `-s`.
  - `--relative-base` with `--relative-to` outside it prints whole paths.
- **The start directory** is the third field of `ProcessInput`, and holds no link
  (`examples/pwd`). So every directory above it is one too.
- **A name outside the start directory cannot be looked at** without a wider root.
- `RT-FS-TEXT-OF-A-LINK` gives the text of a link. `file_metadata` says that a name
  is a link, without following it.

If a fixed input is false on the landed base, stop and report the mismatch.

## The one refusal

A path may leave the start directory by `..`, by `/` or by a link. As long as it
only goes up, or comes back down along the start directory's own text, the tool knows
the answer and prints it: `realpath ..` and an absolute link to a file inside work.
Where it must look at another name outside, it cannot know whether that is a link.
It says so on stderr, prints nothing for that operand, goes on with the next, and
exits 1. With `-s` and `-m` together it need not look, and answers.

## Accepted divergences, each with its own row

- The refusal above, and the standing list (`evt_3bjbtwcp2k4n4`,
  `evt_3jp842vvmg5fn`).

## Acceptance

- **AC-1.** Rows against GNU in the interpreter for every command of `out.txt` that
  is not a stated divergence: stdout, stderr and exit.
- **AC-2.** **Proved in the text,** for the part that only works on names: the path
  that is printed has no empty name, no `.` and no `..`; and the path relative to a
  directory, read from that directory, gives the whole path back.
- **AC-3.** Mutations, each red in a named row: `..` after a link is taken from the
  text with `-P`; a missing name in the middle is accepted without `-m`; a link
  loop is not counted; the refusal prints a guess.
- **AC-4.** The native clause: the first refusal of `ken native-build`, or that it
  builds, or after how long it was stopped. CI is green.

## Stop

- The tool prints a wrong path with exit 0 in any case.
- A walk over names is needed that `Capability.Filesystem.Path` should have. Say
  which one, and write it in the tool.

Checks: 3 fired: no other node names `realpath`; `examples/pwd` and `rm` have each
their own reading of a path. 8 fired: `chain/..` separates `-L` from `-P`, which
`ld/..` does not.
